//! The Office web server: Axum routes over a shared calendar, corpus,
//! templates, reminder feed, and optional usage store.

mod api;
mod cache;
#[cfg(test)]
mod compression_tests;
mod crawl;
// build.rs trims and stamps the stylesheet with this module; the library
// compiles it only to test it.
#[cfg(test)]
mod css;
mod etag;
mod feasts;
mod handlers;
mod http;
mod ics;
mod moved;
pub mod pwa;
pub mod usage;
pub mod web_time;

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderMap, Method, Response, StatusCode, Uri, header};
use axum::routing::any;
use calendar::CalendarData;
use office::Engine;
use render_html::Pages;
use tools::fs::FsData;
use tower_http::compression::{
    CompressionLayer,
    predicate::{DefaultPredicate, NotForContentType, Predicate},
};

use crate::cache::YearCache;
use crate::handlers::Req;
use crate::http::{Query, bad_request, redirect, unescape_path};
use crate::usage::{BeaconBody, MAX_BEACON, Store};

/// Everything a request reads, loaded once and shared.
pub struct Server {
    engine: Engine,
    cache: YearCache,
    pages: Pages,
    /// Hashing the binary and the data takes as long as loading the engine,
    /// so it waits until the server listens; see [`Server::version`].
    version: OnceLock<String>,
    data_dir: PathBuf,
    usage: Option<Store>,
    /// The host every other host forwards to; see [`moved`].
    canonical: Option<String>,
}

/// Application endpoints; Axum owns path matching.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Api,
    UsageEvent,
    DayMarks,
    UsageDashboard,
    Static,
    ServiceWorker,
    Ics,
    Reminders,
    Privacy,
    About,
    Beta,
    Calendar,
    Feast,
    MatinsPreview,
    Robots,
    Sitemap,
    Root,
}

impl Server {
    /// Loads the engine and templates from `data_dir`.
    pub fn new(data_dir: &Path) -> Result<Server, String> {
        let src = FsData::new(data_dir);
        let engine = Engine::load(&src).map_err(|e| format!("creating office engine: {e}"))?;
        let calendar = CalendarData::load(&src).map_err(|e| format!("loading calendar data: {e}"))?;
        let pages = Pages::new(pwa::asset_url)
            .map_err(|e| format!("parsing templates: {e}"))?
            .with_first_light(Self::local_year())
            .with_chant(office::chant::offers_chant(&engine.texts));
        Ok(Server {
            engine,
            cache: YearCache::new(calendar),
            pages,
            version: OnceLock::new(),
            data_dir: data_dir.to_path_buf(),
            usage: None,
            canonical: None,
        })
    }

    /// Opens the usage database named by `OFFICE_USAGE_DB`, if any. A
    /// database that will not open disables metrics, never the site.
    pub fn open_usage_from_env(&mut self) {
        let Ok(path) = std::env::var("OFFICE_USAGE_DB") else { return };
        if path.is_empty() {
            return;
        }
        match Store::open(&path) {
            Ok(store) => self.usage = Some(store),
            Err(e) => eprintln!("warn: usage metrics disabled: {e}"),
        }
    }

    /// Reads `OFFICE_CANONICAL_HOST`: when set, requests for any other host forward there.
    pub fn canonical_host_from_env(&mut self) {
        let raw = std::env::var("OFFICE_CANONICAL_HOST").unwrap_or_default();
        if raw.trim().is_empty() {
            return;
        }
        match moved::parse_host(&raw) {
            Some(host) => self.canonical = Some(host),
            None => eprintln!("warn: OFFICE_CANONICAL_HOST is not a host name; not forwarding"),
        }
    }

    fn handle(&self, route: Route, method: &Method, uri: &Uri, headers: &HeaderMap, body: BeaconBody) -> (Response<Body>, Option<String>) {
        let raw_query = uri.query().unwrap_or("");
        let Some(path) = unescape_path(uri.path()) else { return (bad_request(), None) };
        let query = Query::parse(raw_query);
        let host = headers.get(header::HOST).and_then(|h| h.to_str().ok()).or_else(|| uri.authority().map(|a| a.as_str())).unwrap_or("");
        let site = match self.canonical.as_deref() {
            Some(canonical) => format!("https://{canonical}"),
            None => ics::base_url(headers, host),
        };
        let req = Req { method, headers, path: &path, query: &query, site: &site };
        if let Some(canonical) = self.canonical.as_deref()
            && moved::is_elsewhere(host, canonical)
        {
            match route {
                // Clients that already hold these URLs keep using them where they are.
                Route::UsageEvent | Route::Static | Route::DayMarks | Route::Api => {}
                Route::Ics => return (self.ics(&query, &format!("https://{canonical}")), None),
                Route::ServiceWorker => return (moved::farewell_worker(), None),
                Route::UsageDashboard
                | Route::Reminders
                | Route::Privacy
                | Route::About
                | Route::Beta
                | Route::Calendar
                | Route::Feast
                | Route::MatinsPreview
                | Route::Robots
                | Route::Sitemap
                | Route::Root => {
                    let target = uri.path_and_query().map(|p| p.as_str()).unwrap_or("/");
                    return (moved::forward(canonical, method, headers, target), None);
                }
            }
        }
        // The pages answer a request for the copy the reader holds with "not modified" (see etag).
        // Preview pages carry `Cache-Control: no-store` and `X-Robots-Tag`, so they stay outside ETag caching.
        let page = matches!(route, Route::Reminders | Route::Privacy | Route::About | Route::Calendar | Route::Feast | Route::Root)
            && (method == Method::GET || method == Method::HEAD);
        let context = page.then(|| {
            let target = uri.path_and_query().map(|p| p.as_str()).unwrap_or("/");
            etag::context(self.version(), &site, target, headers, web_time::now_in(&self.user_location(&req)), Server::local_year())
        });
        if let Some(held) = context.as_deref().and_then(|c| etag::held_in_context(headers, c)) {
            return (etag::not_modified(&held), None);
        }
        let resp = match route {
            Route::Api => self.api(&req),
            Route::UsageEvent => usage::handle_event(self.usage.as_ref(), method, headers, host, self.canonical.as_deref(), body),
            Route::DayMarks => self.day_marks(method, path.trim_start_matches("/api/day-marks/")),
            Route::UsageDashboard => usage::handle_dashboard(self.usage.as_ref(), &self.cache, &self.pages, method, &query),
            Route::Static => pwa::serve_static(&path, query.get("v"), headers),
            Route::ServiceWorker => pwa::service_worker(self.version()),
            Route::Ics => self.ics(&query, &ics::base_url(headers, host)),
            Route::Reminders => self.reminders(&req),
            Route::Privacy => self.privacy(&req),
            Route::About => self.about(&req),
            // The Android app's closed-test sign-up, retired now the app is on Google Play.
            Route::Beta => redirect("/", StatusCode::MOVED_PERMANENTLY),
            Route::Calendar => self.calendar(&req),
            Route::Feast => self.feast(&req),
            Route::MatinsPreview => self.matins_preview(&req),
            Route::Robots => crawl::robots(&site),
            Route::Sitemap => crawl::sitemap(&site, Server::local_year(), self.cache.feasts()),
            Route::Root => self.root(&req),
        };
        let tag_context = context.filter(|_| resp.status() == StatusCode::OK);
        (resp, tag_context)
    }

    /// Composes `year`'s calendar months ahead of the first request for them.
    fn warm_year(&self, year: i32) {
        if let Err(e) = self.cache.months(year, &self.engine) {
            eprintln!("warn: pre-warming cache for {year}: {e}");
        }
    }

    /// The build stamp on the service worker and its page cache, computed
    /// on first use. [`run`] computes it in the background as soon as the
    /// server listens; a request that comes first waits for it.
    pub fn version(&self) -> &str {
        self.version.get_or_init(|| pwa::compute_version(&self.data_dir))
    }
}

/// Construct the same router for production and request-level tests.
impl Server {
    pub fn router(self: Arc<Self>) -> Router {
        let endpoint = |route| {
            let server = Arc::clone(&self);
            any(move |req: Request| entry(Arc::clone(&server), route, req))
        };
        let root = Arc::clone(&self);
        Router::new()
            .route("/api/usage", endpoint(Route::UsageEvent))
            .route("/api/day-marks/{year}", endpoint(Route::DayMarks))
            .route("/api", endpoint(Route::Api))
            .route("/api/", endpoint(Route::Api))
            .route("/api/{*path}", endpoint(Route::Api))
            .route("/admin/usage", endpoint(Route::UsageDashboard))
            .route("/sw.js", endpoint(Route::ServiceWorker))
            .route("/office.ics", endpoint(Route::Ics))
            .route("/reminders", endpoint(Route::Reminders))
            .route("/privacy", endpoint(Route::Privacy))
            .route("/about", endpoint(Route::About))
            .route("/beta", endpoint(Route::Beta))
            .route("/calendar", endpoint(Route::Calendar))
            .route("/calendar/", endpoint(Route::Calendar))
            .route("/calendar/{*path}", endpoint(Route::Calendar))
            .route("/feast", endpoint(Route::Feast))
            .route("/feast/", endpoint(Route::Feast))
            .route("/feast/{*path}", endpoint(Route::Feast))
            .route("/preview/matins", endpoint(Route::MatinsPreview))
            .route("/preview/matins/", endpoint(Route::MatinsPreview))
            .route("/preview/matins/{date}", endpoint(Route::MatinsPreview))
            .route("/preview/matins/lessons", endpoint(Route::MatinsPreview))
            .route("/preview/matins/lessons/", endpoint(Route::MatinsPreview))
            .route("/preview/matins/lessons/{date}", endpoint(Route::MatinsPreview))
            .route("/robots.txt", endpoint(Route::Robots))
            .route("/sitemap.xml", endpoint(Route::Sitemap))
            .fallback(move |req: Request| entry(Arc::clone(&root), Route::Root, req))
            .layer(CompressionLayer::new().compress_when(DefaultPredicate::new().and(NotForContentType::const_new("font/"))))
            // Static routes negotiate their own precompressed copies, including identity.
            .route("/static", endpoint(Route::Static))
            .route("/static/", endpoint(Route::Static))
            .route("/static/{*path}", endpoint(Route::Static))
    }
}

async fn entry(server: Arc<Server>, route: Route, req: Request) -> Response<Body> {
    let (parts, body) = req.into_parts();
    // Only the beacon reads a body, and never more than it allows.
    let beacon = if route == Route::UsageEvent && parts.method == Method::POST {
        axum::body::to_bytes(body, MAX_BEACON).await.ok().map(|b| b.to_vec())
    } else {
        Some(Vec::new())
    };
    let (headers, resp, tag_context) = {
        let task = tokio::task::spawn_blocking(move || {
            let (resp, tag_context) = server.handle(route, &parts.method, &parts.uri, &parts.headers, beacon);
            (parts.headers, resp, tag_context)
        });
        match task.await {
            Ok(out) => out,
            Err(e) => {
                eprintln!("request failed: {e}");
                return http::http_error("Internal server error", StatusCode::INTERNAL_SERVER_ERROR);
            }
        }
    };
    let Some(context) = tag_context else { return resp };
    // Composed: a copy from an earlier build with these very bytes is still the page.
    let (parts, body) = resp.into_parts();
    let bytes = match axum::body::to_bytes(body, usize::MAX).await {
        Ok(bytes) => bytes,
        Err(e) => return http::http_error(&format!("reading page: {e}"), StatusCode::INTERNAL_SERVER_ERROR),
    };
    let content = etag::content(&bytes);
    let tag = etag::tag(&context, &content);
    if etag::holds_content(&headers, &content) {
        // As the page would have been sent: its caching and indexing rules.
        let mut resp = etag::not_modified(&tag);
        for name in [header::CACHE_CONTROL, header::HeaderName::from_static("x-robots-tag")] {
            if let Some(value) = parts.headers.get(&name) {
                resp.headers_mut().insert(name, value.clone());
            }
        }
        return resp;
    }
    let mut resp = Response::from_parts(parts, Body::from(bytes));
    // The tag names the reader's cookies, so the page varies with them.
    http::set(&mut resp, header::ETAG, &tag);
    http::set(&mut resp, header::VARY, "Cookie");
    resp
}

/// Binds `addr` before the server loads, so that connections arriving while
/// it loads wait in the backlog instead of being refused. An address of the
/// form `:8080` listens on every interface.
pub fn listen(addr: &str) -> Result<std::net::TcpListener, String> {
    let listener = match addr.strip_prefix(':') {
        Some(port) => {
            std::net::TcpListener::bind(format!("[::]:{port}")).or_else(|_| std::net::TcpListener::bind(format!("0.0.0.0:{port}")))
        }
        None => std::net::TcpListener::bind(addr),
    };
    listener.map_err(|e| format!("listen tcp {addr}: {e}"))
}

/// How long after starting the server waits to compose next year's calendar,
/// so that a machine fresh from a deploy spends its CPU on the readers in front
/// of it first.
const NEXT_YEAR_WARM_DELAY: std::time::Duration = std::time::Duration::from_secs(60);

/// Serves on `listener` (from [`listen`]) until the process ends. In the
/// background the build version is hashed and the current year's calendar
/// page composed at once, so the first visit to it is fast (a year takes
/// about half a second, nearly all of it composing each day's Lauds, Prime
/// and Vespers for the ordo's digest). Next year's follows a minute later: it
/// is one tap from the ordo and enters the offline precache each December.
pub fn run(server: Server, listener: std::net::TcpListener) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let server = Arc::new(server);
        let year = Server::local_year();
        let warm = Arc::clone(&server);
        tokio::task::spawn_blocking(move || {
            warm.version();
            warm.warm_year(year);
        });
        let warm = Arc::clone(&server);
        tokio::spawn(async move {
            tokio::time::sleep(NEXT_YEAR_WARM_DELAY).await;
            let _ = tokio::task::spawn_blocking(move || warm.warm_year(year + 1)).await;
        });
        listener.set_nonblocking(true).map_err(|e| format!("listen: {e}"))?;
        let listener = tokio::net::TcpListener::from_std(listener).map_err(|e| format!("listen: {e}"))?;
        let app = server.router();
        axum::serve(listener, app).await.map_err(|e| format!("server error: {e}"))
    })
}

/// One server over the live data, shared by the tests.
#[cfg(test)]
pub(crate) fn test_server() -> Arc<Server> {
    static SERVER: std::sync::OnceLock<Arc<Server>> = std::sync::OnceLock::new();
    Arc::clone(SERVER.get_or_init(|| Arc::new(Server::new(Path::new("../../data")).unwrap())))
}

#[cfg(test)]
mod routing_tests {
    use super::*;
    use tower::ServiceExt;

    async fn request(method: Method, path: &str, body: impl Into<Body>) -> Response<Body> {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("x-office-usage", "1")
            .header("user-agent", "Mozilla/5.0")
            .body(body.into())
            .unwrap();
        test_server().router().oneshot(request).await.unwrap()
    }

    /// The date picker's marks: a letter a day for an offered year, nothing for another.
    #[tokio::test]
    async fn day_marks_serve_a_letter_a_day_for_offered_years() {
        let year = Server::local_year();
        let resp = request(Method::GET, &format!("/api/day-marks/{year}"), Body::empty()).await;
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.headers().get(header::CONTENT_TYPE).unwrap(), "application/json");
        let body = String::from_utf8(axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
        let days = body.strip_prefix(&format!(r#"{{"year":{year},"days":""#)).and_then(|b| b.strip_suffix(r#""}"#)).expect(&body);
        assert!(days.len() == 365 || days.len() == 366, "{body}");
        assert!(days.chars().all(|c| "wrgvbpWRGVBP".contains(c)), "{body}");
        for path in ["/api/day-marks/1066", "/api/day-marks/20x6", "/api/day-marks/02026"] {
            assert_eq!(request(Method::GET, path, Body::empty()).await.status(), StatusCode::NOT_FOUND, "{path}");
        }
    }

    #[tokio::test]
    async fn routes_serve_pages_assets_and_head() {
        for path in ["/lauds/2026-03-11", "/static/style.css", "/reminders", "/privacy", "/about", "/sw.js"] {
            let get = request(Method::GET, path, Body::empty()).await;
            let head = request(Method::HEAD, path, Body::empty()).await;
            assert_eq!(get.status(), StatusCode::OK, "{path}");
            assert_eq!(head.status(), get.status(), "{path}");
            assert_eq!(head.headers().get(header::CONTENT_TYPE), get.headers().get(header::CONTENT_TYPE));
            assert!(axum::body::to_bytes(head.into_body(), usize::MAX).await.unwrap().is_empty());
        }
        let beta = request(Method::GET, "/beta", Body::empty()).await;
        assert_eq!(beta.status(), StatusCode::MOVED_PERMANENTLY);
        assert_eq!(beta.headers()[header::LOCATION], "/");
        let redirect = request(Method::GET, "/calendar?form=priest", Body::empty()).await;
        assert_eq!(redirect.status(), StatusCode::FOUND);
        let location = redirect.headers()[header::LOCATION].to_str().unwrap();
        assert!(location.starts_with("/calendar/") && location.contains("?form=priest#d-"), "{location}");
        // Today's month, anchored at today: /calendar/YYYY/MM?form=priest#d-YYYY-MM-DD.
        let (month, day) = (&location["/calendar/".len().."/calendar/YYYY/MM".len()], &location[location.len() - 10..]);
        assert_eq!(month.replace('/', "-"), day[..7]);
        assert!(axum::body::to_bytes(redirect.into_body(), usize::MAX).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn other_hosts_forward_to_the_canonical_host() {
        let mut server = Server::new(Path::new("../../data")).unwrap();
        server.canonical = moved::parse_host("example.org");
        let router = Arc::new(server).router();
        let send = |method: Method, host: &str, path: &str, navigate: bool| {
            let mut request = Request::builder().method(method).uri(path).header(header::HOST, host);
            if navigate {
                request = request.header("sec-fetch-mode", "navigate");
            }
            router.clone().oneshot(request.body(Body::empty()).unwrap())
        };
        let body = |resp: Response<Body>| async {
            String::from_utf8(axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap()
        };

        let home = send(Method::GET, "example.org", "/lauds/2026-03-11", true).await.unwrap();
        assert_eq!(home.status(), StatusCode::OK);
        assert!(body(home).await.contains("office-carry"), "the canonical host imports carried settings");

        let old = send(Method::GET, "office.fly.dev", "/lauds/2026-03-11?form=priest", false).await.unwrap();
        assert_eq!(old.status(), StatusCode::MOVED_PERMANENTLY);
        assert_eq!(old.headers()[header::LOCATION], "https://example.org/lauds/2026-03-11?form=priest");
        let nav = send(Method::GET, "office.fly.dev", "/", true).await.unwrap();
        assert_eq!(nav.status(), StatusCode::OK);
        assert!(body(nav).await.contains("location.replace(\"https://example.org\""));

        // Native builds post here without following redirects; feeds and assets stay put.
        let day = send(Method::GET, "office.fly.dev", "/api/v1/days/2026-12-25", false).await.unwrap();
        assert_eq!(day.status(), StatusCode::OK);
        let day_json = axum::body::to_bytes(day.into_body(), usize::MAX).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&day_json).unwrap()["links"]["lauds"],
            "https://example.org/lauds/2026-12-25"
        );

        let beacon = send(Method::POST, "office.fly.dev", "/api/usage", false).await.unwrap();
        assert!(!beacon.status().is_redirection(), "{}", beacon.status());
        let asset = send(Method::GET, "office.fly.dev", &pwa::asset_url("style.css"), false).await.unwrap();
        assert_eq!(asset.status(), StatusCode::OK);
        let feed = send(Method::GET, "office.fly.dev", "/office.ics?lauds=06:00&tz=America/New_York", false).await.unwrap();
        assert_eq!(feed.status(), StatusCode::OK);
        let feed = body(feed).await;
        assert!(feed.contains("https://example.org/") && !feed.contains("office.fly.dev"), "feed links point at the canonical host");

        let worker = body(send(Method::GET, "office.fly.dev", "/sw.js", false).await.unwrap()).await;
        assert!(worker.contains("unregister") && !worker.contains("PRECACHE_DAYS"));
        let worker = body(send(Method::GET, "example.org", "/sw.js", false).await.unwrap()).await;
        assert!(worker.contains("PRECACHE_DAYS"));
    }

    #[tokio::test]
    async fn an_unchanged_page_is_not_sent_again() {
        let get = |path: &str, cookie: &str, tag: Option<&str>| {
            let mut request = Request::builder().uri(path).header(header::COOKIE, cookie).header(header::ACCEPT_ENCODING, "br");
            if let Some(tag) = tag {
                request = request.header(header::IF_NONE_MATCH, tag);
            }
            let router = test_server().router();
            let request = request.body(Body::empty()).unwrap();
            async move {
                let resp = router.oneshot(request).await.unwrap();
                if resp.status() == StatusCode::NOT_MODIFIED {
                    assert_eq!(resp.headers()[header::VARY], "Cookie, Accept-Encoding");
                    assert!(!resp.headers().contains_key(header::CONTENT_ENCODING));
                }
                let (status, tag) = (resp.status(), resp.headers().get(header::ETAG).map(|t| t.to_str().unwrap().to_string()));
                (status, tag, axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap().len())
            }
        };
        // The tag names the reader's hour, so a pair of requests either side of the hour's turn
        // is asked again.
        let hour = || web_time::now_in(&web_time::load_location("America/New_York").unwrap()).1;
        for path in ["/lauds/2026-12-25", "/?date=2026-12-25", "/calendar/2026/12", "/feast/christmas", "/about"] {
            let (tag, again, carried, differs) = loop {
                let before = hour();
                let (status, tag, _) = get(path, "tz=America/New_York", None).await;
                let tag = tag.unwrap_or_else(|| panic!("{path} has no ETag"));
                assert_eq!(status, StatusCode::OK, "{path}");
                assert!(tag.starts_with("W/\""), "{path}: {tag}");
                // The copy held is answered "not modified", with nothing sent.
                let again = get(path, "tz=America/New_York", Some(&tag)).await;
                // A copy from another build (another context) whose bytes are this build's page
                // is still the page; one whose bytes differ is sent again. A list of tags is read
                // as RFC 9110 says.
                let content = tag.trim_end_matches('"').rsplit_once('-').unwrap().1.to_string();
                let carried = get(path, "tz=America/New_York", Some(&format!("\"other\", W/\"0000000000000000-{content}\""))).await;
                let differs = get(path, "tz=America/New_York", Some("W/\"0000000000000000-0000000000000000\"")).await;
                // A tag names its reader's context: another reader's cookies, or another address,
                // are never answered "not modified" by the context alone.
                let context = tag.trim_start_matches("W/\"").split_once('-').unwrap().0.to_string();
                let elsewhere = format!("W/\"{context}-0000000000000000\"");
                let london = get(path, "tz=Europe/London", Some(&elsewhere)).await;
                let other =
                    get(&format!("{path}{}x=1", if path.contains('?') { '&' } else { '?' }), "tz=America/New_York", Some(&elsewhere)).await;
                if hour() == before {
                    assert_eq!(london.0, StatusCode::OK, "{path}: another time zone");
                    assert_eq!(other.0, StatusCode::OK, "{path}: another address");
                    break (tag, again, carried, differs);
                }
            };
            assert_eq!((again.0, again.1.as_deref(), again.2), (StatusCode::NOT_MODIFIED, Some(tag.as_str()), 0), "{path}");
            assert_eq!(
                (carried.0, carried.1.as_deref(), carried.2),
                (StatusCode::NOT_MODIFIED, Some(tag.as_str()), 0),
                "{path}: earlier build"
            );
            assert!(differs.0 == StatusCode::OK && differs.1.as_deref() == Some(tag.as_str()) && differs.2 > 0, "{path}: {differs:?}");
        }
        // Only a page that was found carries a tag.
        let (status, tag, _) = get("/calendar/0001", "", None).await;
        assert_eq!((status, tag), (StatusCode::NOT_FOUND, None));
    }

    #[tokio::test]
    async fn search_engines_find_the_undated_pages_on_the_canonical_host() {
        let mut server = Server::new(Path::new("../../data")).unwrap();
        server.canonical = moved::parse_host("example.org");
        let router = Arc::new(server).router();
        let get = |host: &str, path: &str| {
            let request = Request::builder().uri(path).header(header::HOST, host).body(Body::empty()).unwrap();
            let router = router.clone();
            async move {
                let resp = router.oneshot(request).await.unwrap();
                let status = resp.status();
                (status, String::from_utf8_lossy(&axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap()).into_owned())
            }
        };

        let (status, robots) = get("example.org", "/robots.txt").await;
        assert_eq!(status, StatusCode::OK);
        assert!(robots.contains("Disallow: /admin/") && robots.contains("Sitemap: https://example.org/sitemap.xml"), "{robots}");
        // The dated days and hours are kept from crawlers; the undated ones are not.
        for line in ["Disallow: /?date=", "Disallow: /lauds/", "Disallow: /lauds?date=", "Disallow: /compline/"] {
            assert!(robots.lines().any(|l| l == line), "{line}: {robots}");
        }
        assert!(!robots.lines().any(|l| l == "Disallow: /lauds" || l == "Disallow: /"), "{robots}");
        let (_, sitemap) = get("example.org", "/sitemap.xml").await;
        for page in ["/", "/lauds", "/compline", "/privacy", "/about"] {
            assert!(sitemap.contains(&format!("<loc>https://example.org{page}</loc>")), "{page}: {sitemap}");
        }
        assert!(!sitemap.contains("<loc>https://example.org/calendar</loc>"), "the bare ordo address only redirects");
        let (status, _) = get("office.fly.dev", "/robots.txt").await;
        assert_eq!(status, StatusCode::MOVED_PERMANENTLY);

        let canonical = |path: &str| format!("rel=\"canonical\" href=\"{}\"", path.replace('/', "&#x2f;"));
        let (_, today) = get("example.org", "/lauds?form=priest").await;
        assert!(today.contains(&canonical("https://example.org/lauds")) && !today.contains("noindex"));
        let (_, dated) = get("example.org", "/lauds?date=2026-12-25").await;
        assert!(dated.contains(&canonical("https://example.org/lauds/2026-12-25")) && dated.contains("noindex"));
        assert!(dated.contains("Lauds for Friday, December 25, 2026: The Nativity of Our Lord."), "the preview names the feast");
        let (_, home) = get("example.org", "/").await;
        assert!(home.contains("og:title\" content=\"Daily Office\"") && !home.contains("noindex"));
        // A search result shows what was crawled days ago, so an undated page's title and
        // description name no day, and the day's heading is kept out of the snippet.
        let title = |page: &str| page.split("<title>").nth(1).and_then(|t| t.split("</title>").next()).unwrap_or("").to_string();
        assert_eq!(title(&home), "Daily Office — The Benedictine Divine Office for the Orthodox Western Rite");
        assert_eq!(title(&today), "Lauds — Daily Office");
        assert!(
            today.contains("<meta name=\"description\" content=\"Lauds for today in the Benedictine Divine Office of the Antiochian Western Rite Vicariate, composed for the day with its feast, psalms, hymn and propers.\">"),
            "{today}"
        );
        assert!(home.contains("data-nosnippet") && today.contains("data-nosnippet"));
        assert_eq!(title(&dated), "Lauds — Friday, December 25, 2026", "a dated hour keeps its date");
        let (_, dated_home) = get("example.org", "/?date=2026-12-25").await;
        assert_eq!(title(&dated_home), "Daily Office — Friday, December 25, 2026");
        assert!(!dated_home.contains("ld+json") && !today.contains("ld+json"), "only home names the site");
        let site_data = home
            .split("<script type=\"application/ld+json\">")
            .nth(1)
            .and_then(|s| s.split("</script>").next())
            .expect("home names the site");
        let site_data: serde_json::Value = serde_json::from_str(site_data).expect(site_data);
        assert_eq!(site_data["@type"], "WebSite");
        assert_eq!(site_data["url"], "https://example.org/");
        assert!(home.contains("icons&#x2f;share-card.png") && home.contains("summary_large_image"));
        let (status, _) = get("example.org", &pwa::asset_url("icons/share-card.png")).await;
        assert_eq!(status, StatusCode::OK, "the preview card is served");
        let this_year = Server::local_year();
        let (_, far) = get("example.org", &format!("/calendar/{}", this_year - 10)).await;
        assert!(far.contains("noindex"));
        // A crawler follows the year links only to the years search indexes, not a year at a
        // time from end to end: each new year is a year's calendar built on the server.
        assert_eq!(far.matches("rel=\"nofollow\"").count(), 2, "neither neighbour of a far year is indexed");
        // Nor month by month across the years.
        let (_, january) = get("example.org", &format!("/calendar/{}/01", this_year - 10)).await;
        assert!(january.contains("rel=\"nofollow\"><span class=\"continuation-label\">Previous month"), "{january}");
        let (_, this_january) = get("example.org", &format!("/calendar/{this_year}/12")).await;
        assert!(!this_january.contains("rel=\"nofollow\"><span class=\"continuation-label\">Next month"), "next year is indexed");
        // Nor is a year beyond the ones every front offers built at all.
        let years = presentation::offered_years(this_year);
        let (before, after) = (years.start() - 1, years.end() + 1);
        for path in [
            format!("/calendar/{before}"),
            format!("/calendar/{after}/01"),
            "/calendar/4294969196".to_string(),
            format!("/lauds/{after}-01-01"),
            format!("/?date={before}-12-31"),
        ] {
            let (status, _) = get("example.org", &path).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        }
        let (_, current) = get("example.org", &format!("/calendar/{this_year}")).await;
        let nofollow = format!("{}\" rel=\"nofollow\"", this_year - 1);
        assert!(current.contains(&nofollow) && current.matches("rel=\"nofollow\"").count() == 1, "next year is followed, last year not");
        let (_, missing) = get("example.org", "/nowhere").await;
        assert!(missing.contains("noindex") && !missing.contains("rel=\"canonical\""));
    }

    #[tokio::test]
    async fn framework_rejects_noncanonical_paths() {
        for path in ["/lauds//2026-03-11", "/./lauds/2026-03-11", "/lauds/../prime/2026-03-11", "/%73tatic/app.js", "/%73w.js"] {
            assert_eq!(request(Method::GET, path, Body::empty()).await.status(), StatusCode::NOT_FOUND, "{path}");
        }
        for path in
            ["/static", "/static/", "/static/fonts", "/static/fonts/", "/static/style.css/", "/static/../data/review/provenance.csv"]
        {
            assert_eq!(request(Method::GET, path, Body::empty()).await.status(), StatusCode::NOT_FOUND, "{path}");
        }
        let asset = request(Method::GET, &pwa::asset_url("style.css"), Body::empty()).await;
        assert_eq!(asset.headers()[header::CACHE_CONTROL], "public, max-age=31536000, immutable");
        assert!(!asset.headers().contains_key(header::ACCEPT_RANGES));
        for path in ["/lauds/2026-03-11%", "/lauds/2026-03-11%zz"] {
            assert_eq!(request(Method::GET, path, Body::empty()).await.status(), StatusCode::BAD_REQUEST);
        }
    }

    #[tokio::test]
    async fn beacons_enforce_limits_and_methods() {
        let get = request(Method::GET, "/api/usage", Body::empty()).await;
        assert_eq!(get.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(get.headers()[header::ALLOW], "POST");
        assert_eq!(request(Method::POST, "/api/usage", "lauds").await.status(), StatusCode::NO_CONTENT);
        assert_eq!(request(Method::POST, "/api/usage", "x".repeat(MAX_BEACON + 1)).await.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn matins_preview_aligns_the_clergy_only_gospel_greeting() {
        let response = request(Method::GET, "/preview/matins/2026-11-29", Body::empty()).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = String::from_utf8(axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap();
        assert!(body.contains(r#"data-leader-slot="matins-gospel-greeting" data-leaders="deacon priest""#));
        assert_eq!(body.matches("The Lesson from the Holy Gospel according to S. Luke.").count(), 1);
    }

    #[tokio::test]
    async fn matins_preview_is_unlisted_and_not_indexed() {
        async fn body_text(resp: Response<Body>) -> String {
            String::from_utf8(axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap().to_vec()).unwrap()
        }
        // Public /matins stays 404 until Matins graduates from preview.
        assert_eq!(request(Method::GET, "/matins", Body::empty()).await.status(), StatusCode::NOT_FOUND);
        assert_eq!(request(Method::GET, "/matins/2026-11-02", Body::empty()).await.status(), StatusCode::NOT_FOUND);

        // Unlisted /preview/matins/2026-11-02 serves Matins with noindex, X-Robots-Tag, the usage
        // beacon's day (Matins is counted as an hour), and preview-scoped date navigation.
        let resp = request(Method::GET, "/preview/matins/2026-11-02", Body::empty()).await;
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.headers()["x-robots-tag"], "noindex, nofollow");
        assert_eq!(resp.headers()[header::CACHE_CONTROL], "no-store");
        assert!(!resp.headers().contains_key(header::ETAG), "no-store preview must not carry an ETag");
        // Conditional GETs must never answer 304 and drop X-Robots-Tag / Cache-Control: no-store.
        let cond = Request::builder()
            .method(Method::GET)
            .uri("/preview/matins/2026-11-02")
            .header(header::IF_NONE_MATCH, "W/\"0000000000000000-0000000000000000\"")
            .body(Body::empty())
            .unwrap();
        let cond_resp = test_server().router().oneshot(cond).await.unwrap();
        assert_eq!(cond_resp.status(), StatusCode::OK);
        assert_eq!(cond_resp.headers()["x-robots-tag"], "noindex, nofollow");
        assert_eq!(cond_resp.headers()[header::CACHE_CONTROL], "no-store");
        let body = body_text(resp).await;
        assert!(body.contains("<meta name=\"robots\" content=\"noindex\">"), "preview must carry noindex");
        assert!(body.contains("data-usage-when=\"2026-11-02\""), "preview must emit the usage beacon's day");
        assert!(!body.contains("rel=\"canonical\""), "preview must not emit a canonical link");
        assert!(body.contains("preview-notice"), "preview must display the preview notice");
        assert!(body.contains("action=\"&#x2f;preview&#x2f;matins\""), "date jump stays on preview route");
        assert!(body.contains("&#x2f;preview&#x2f;matins&#x2f;2026-11-01"), "prev day stays on preview route");
        assert!(body.contains("&#x2f;preview&#x2f;matins&#x2f;2026-11-03"), "next day stays on preview route");

        // The daily devotion has the same boundary and date controls, including
        // for a reader without script using the undated bookmark or date form.
        for path in ["/preview/matins/lessons", "/preview/matins/lessons?date=2026-11-02", "/preview/matins/lessons/2026-07-13"] {
            let resp = request(Method::GET, path, Body::empty()).await;
            assert_eq!(resp.status(), StatusCode::OK, "{path}");
            assert_eq!(resp.headers()["x-robots-tag"], "noindex, nofollow");
            assert_eq!(resp.headers()[header::CACHE_CONTROL], "no-store");
            let body = body_text(resp).await;
            assert!(body.contains("action=\"&#x2f;preview&#x2f;matins&#x2f;lessons\""));
            assert!(body.contains("class=\"lesson-heading\""));
            assert!(!body.contains("class=\"psalm\"") && !body.contains("class=\"leader-selector\""));
        }

        // Crawlers and sitemaps stay off /preview/.
        let robots = body_text(request(Method::GET, "/robots.txt", Body::empty()).await).await;
        assert!(robots.contains("Disallow: /preview/\n"), "{robots}");
        let sitemap = body_text(request(Method::GET, "/sitemap.xml", Body::empty()).await).await;
        assert!(!sitemap.contains("matins") && !sitemap.contains("preview"), "{sitemap}");

        // Home and Lauds never link to Matins.
        let home = body_text(request(Method::GET, "/", Body::empty()).await).await;
        assert!(!home.contains("/preview/matins") && !home.contains("href=\"/matins"));
        let lauds = body_text(request(Method::GET, "/lauds/2026-11-02", Body::empty()).await).await;
        assert!(!lauds.contains("/preview/matins") && !lauds.contains("href=\"/matins"));
    }
}
