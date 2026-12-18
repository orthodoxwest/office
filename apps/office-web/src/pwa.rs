//! Static assets, their content stamps, the service worker, and the build
//! version that names its cache. Only named embedded assets are public;
//! directories and filesystem redirects are not application routes.

use std::io::Read as _;
use std::path::Path;

use axum::body::Body;
use axum::http::{HeaderMap, Response, StatusCode, header};
use sha2::{Digest, Sha256};

use crate::http::{http_error, response, set};

struct Asset {
    name: &'static str,
    body: &'static [u8],
    stamp: &'static str,
    compressed: Option<Compressed>,
}

struct Compressed {
    br: Option<&'static [u8]>,
    gzip: Option<&'static [u8]>,
}

include!(concat!(env!("OUT_DIR"), "/static_files.rs"));

/// An embedded file's bytes, by path under the embedding directory.
pub fn file(name: &str) -> Option<&'static [u8]> {
    FILES.iter().find(|asset| asset.name == name).map(|asset| asset.body)
}

/// An embedded file's content stamp, the `v` its URLs carry. A file keeps
/// its stamp, and so its cached copy, across deploys that leave it alone.
pub fn stamp(name: &str) -> Option<&'static str> {
    FILES.iter().find(|asset| asset.name == name).map(|asset| asset.stamp)
}

/// The URL of an asset under /static/, stamped with its content.
pub fn asset_url(name: &str) -> String {
    let name = name.strip_prefix('/').unwrap_or(name);
    render_html::links::static_url(name, stamp(&format!("static/{name}")).unwrap_or(""))
}

/// A deterministic build identifier: the SHA-256 of the server binary and every data file (path and
/// contents, depth first with each directory sorted by name), cut to 12 hex digits. It changes
/// exactly when a deploy can change a page.
pub fn compute_version(data_dir: &Path) -> String {
    let mut h = Sha256::new();
    if let Ok(exe) = std::env::current_exe() {
        hash_file(&exe, &mut h);
    }
    walk_data(data_dir, "", &mut h);
    let digest = h.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect::<String>()[..12].to_string()
}

/// Streams a file into the hash rather than holding it in memory; the
/// server binary alone is tens of megabytes.
fn hash_file(path: &Path, h: &mut Sha256) {
    let Ok(mut f) = std::fs::File::open(path) else { return };
    let mut buf = [0u8; 64 * 1024];
    // Reading a symlinked directory as a file fails before any bytes.
    while let Ok(n @ 1..) = f.read(&mut buf) {
        h.update(&buf[..n]);
    }
}

/// Visits each directory's entries sorted by name, descending into a
/// directory where it sorts, and does not follow symlinked ones.
fn walk_data(dir: &Path, rel: &str, h: &mut Sha256) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if rel.is_empty() { name } else { format!("{rel}/{name}") };
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if is_dir {
            walk_data(&entry.path(), &path, h);
            continue;
        }
        h.update(path.as_bytes());
        hash_file(&entry.path(), h);
    }
}

/// Content types for embedded assets; unrecognized extensions fall back to inspecting the content.
fn content_type(name: &str, body: &[u8]) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    match ext {
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "webp" => "image/webp",
        "jpg" | "jpeg" => "image/jpeg",
        "json" => "application/json",
        "html" | "htm" => "text/html; charset=utf-8",
        "txt" => "text/plain; charset=utf-8",
        "webmanifest" => "application/manifest+json",
        "woff2" => "font/woff2",
        _ if std::str::from_utf8(&body[..body.len().min(512)]).is_ok() => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// A coding and its quality in thousandths. Ignore malformed weights.
fn coding(item: &str) -> Option<(&str, u16)> {
    let Some((name, weight)) = item.split_once(';') else { return Some((item.trim(), 1000)) };
    let (key, value) = weight.split_once('=')?;
    if !key.trim().eq_ignore_ascii_case("q") {
        return None;
    }
    let value = value.trim();
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    if fraction.len() > 3 || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let q = match whole {
        "1" if fraction.bytes().all(|b| b == b'0') => 1000,
        "0" => fraction.bytes().zip([100, 10, 1]).map(|(b, scale)| u16::from(b - b'0') * scale).sum(),
        _ => return None,
    };
    Some((name.trim(), q))
}

impl Compressed {
    /// Explicit weights override the wildcard. Identity is the fallback unless refused.
    fn negotiate(&self, headers: &HeaderMap, raw: &'static [u8]) -> Option<(Option<&'static str>, &'static [u8])> {
        let (mut br, mut gzip, mut identity, mut wildcard) = (None, None, None, None);
        for value in headers.get_all(header::ACCEPT_ENCODING).iter().filter_map(|h| h.to_str().ok()) {
            for (name, q) in value.split(',').filter_map(coding) {
                if name.eq_ignore_ascii_case("br") {
                    br = Some(q);
                } else if name.eq_ignore_ascii_case("gzip") || name.eq_ignore_ascii_case("x-gzip") {
                    gzip = Some(q);
                } else if name.eq_ignore_ascii_case("identity") {
                    identity = Some(q);
                } else if name == "*" {
                    wildcard = Some(q);
                }
            }
        }
        // max_by_key takes the last of equal weights, so Brotli wins ties.
        let identity = identity.unwrap_or(if wildcard == Some(0) { 0 } else { 1 });
        [
            (identity, None, Some(raw)),
            (gzip.or(wildcard).unwrap_or(0), Some("gzip"), self.gzip),
            (br.or(wildcard).unwrap_or(0), Some("br"), self.br),
        ]
        .into_iter()
        .filter(|(q, _, _)| *q > 0)
        .filter_map(|(q, encoding, bytes)| Some((q, encoding, bytes?)))
        .max_by_key(|(q, _, _)| *q)
        .map(|(_, encoding, bytes)| (encoding, bytes))
    }
}

/// Serves an exact embedded asset: immutable for a year under its current
/// stamp, revalidated when unstamped. A stamp from another build (a page
/// cached before a deploy, or a machine mid-rollout) still gets this build's
/// bytes but must not be stored, or they would sit under a URL that promises
/// other content. No host filesystem access or directory listings.
pub fn serve_static(url_path: &str, v: &str, headers: &HeaderMap) -> Response<Body> {
    let Some(name) = url_path.strip_prefix("/static/") else {
        return http_error("404 page not found", StatusCode::NOT_FOUND);
    };
    let Some(asset) = FILES.iter().find(|a| a.name.strip_prefix("static/") == Some(name)) else {
        return http_error("404 page not found", StatusCode::NOT_FOUND);
    };
    let cache = match v {
        "" => "no-cache",
        v if v == asset.stamp => "public, max-age=31536000, immutable",
        _ => "no-store",
    };
    let mut resp = if let Some(compressed) = &asset.compressed {
        let Some((encoding, body)) = compressed.negotiate(headers, asset.body) else {
            let mut resp = response(StatusCode::NOT_ACCEPTABLE, Body::empty());
            set(&mut resp, header::VARY, "Accept-Encoding");
            return resp;
        };
        let mut resp = response(StatusCode::OK, body);
        set(&mut resp, header::VARY, "Accept-Encoding");
        if let Some(encoding) = encoding {
            set(&mut resp, header::CONTENT_ENCODING, encoding);
        }
        resp
    } else {
        response(StatusCode::OK, asset.body)
    };
    set(&mut resp, header::CONTENT_TYPE, content_type(name, asset.body));
    set(&mut resp, header::CACHE_CONTROL, cache);
    resp
}

/// The service worker at the site root, stamped with the build version so
/// every deploy installs a fresh worker, and given every asset's stamp so it
/// precaches the URLs pages request.
pub fn service_worker(version: &str) -> Response<Body> {
    let Some(src) = file("static/sw.js") else {
        return http_error("service worker unavailable", StatusCode::INTERNAL_SERVER_ERROR);
    };
    let stamps: Vec<String> = FILES.iter().map(|asset| format!("\"/{}\": \"{}\"", asset.name, asset.stamp)).collect();
    let body = String::from_utf8_lossy(src).replace("__VERSION__", version).replace("/*__ASSET_STAMPS__*/", &stamps.join(", "));
    let mut resp = response(StatusCode::OK, body);
    set(&mut resp, header::CONTENT_TYPE, "text/javascript; charset=utf-8");
    set(&mut resp, header::CACHE_CONTROL, "no-cache");
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negotiation_uses_only_available_copies_and_respects_exclusions_across_header_lines() {
        let compressed = Compressed { br: None, gzip: Some(b"gz") };
        let mut headers = HeaderMap::new();
        headers.append(header::ACCEPT_ENCODING, "br".parse().unwrap());
        headers.append(header::ACCEPT_ENCODING, "gzip;q=0.5".parse().unwrap());
        assert_eq!(compressed.negotiate(&headers, b"raw"), Some((Some("gzip"), b"gz".as_slice())));

        headers.insert(header::ACCEPT_ENCODING, "br;q=0, gzip;q=0".parse().unwrap());
        headers.append(header::ACCEPT_ENCODING, "identity;q=0".parse().unwrap());
        let refused = serve_static("/static/style.css", "", &headers);
        assert_eq!(refused.status(), StatusCode::NOT_ACCEPTABLE);
        assert_eq!(refused.headers()[header::VARY], "Accept-Encoding");
    }

    /// The chant engine chant.js lays scores out with is built from the neuma the server engraves
    /// with; `make neuma-web` builds it again when the pin moves.
    #[test]
    fn the_browser_engine_is_the_pinned_neuma() {
        let cargo = include_str!("../../../Cargo.toml");
        let pin = |dep: &str| {
            cargo
                .lines()
                .find(|l| l.starts_with(&format!("{dep} = ")))
                .and_then(|l| l.split("rev = \"").nth(1))
                .and_then(|r| r.split('"').next())
                .unwrap_or_else(|| panic!("{dep}'s rev in Cargo.toml"))
        };
        let rev = pin("neuma");
        assert_eq!(pin("neuma-mobile"), rev, "the apps engrave with the same neuma as the web");
        let module = std::str::from_utf8(file("static/neuma.mjs").expect("static/neuma.mjs")).unwrap();
        let first = module.lines().next().unwrap();
        assert!(first.starts_with(&format!("// neuma {rev} ")), "static/neuma.mjs is not neuma {rev}; run make neuma-web: {first}");
        let wasm = file("static/neuma.wasm").expect("static/neuma.wasm");
        assert!(wasm.starts_with(b"\0asm"));
        assert_eq!(content_type("neuma.wasm", wasm), "application/wasm");
    }

    #[test]
    fn service_worker_learns_every_asset_stamp() {
        let resp = service_worker("build1");
        let body = String::from_utf8(
            tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap()
                .block_on(axum::body::to_bytes(resp.into_body(), usize::MAX))
                .unwrap()
                .to_vec(),
        )
        .unwrap();
        assert!(body.contains(r#"var VERSION = "build1";"#));
        assert!(!body.contains("__ASSET_STAMPS__"));
        let font = stamp("static/fonts/eb-garamond-regular.woff2").unwrap();
        assert!(body.contains(&format!(r#""/static/fonts/eb-garamond-regular.woff2": "{font}""#)));
    }

    #[test]
    fn compute_version_is_deterministic_and_data_sensitive() {
        let dir = std::env::temp_dir().join(format!("office-version-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "one").unwrap();
        let v1 = compute_version(&dir);
        assert_eq!(v1, compute_version(&dir));
        assert_eq!(v1.len(), 12);
        std::fs::write(dir.join("a.txt"), "two").unwrap();
        assert_ne!(compute_version(&dir), v1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn assets_keep_mime_types_and_stamped_cache_policy() {
        let current = stamp("static/style.css").unwrap();
        let headers = HeaderMap::new();
        let r = serve_static("/static/style.css", current, &headers);
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()[header::CONTENT_TYPE], "text/css; charset=utf-8");
        assert_eq!(r.headers()[header::CACHE_CONTROL], "public, max-age=31536000, immutable");
        let r = serve_static("/static/style.css", "", &headers);
        assert_eq!(r.headers()[header::CACHE_CONTROL], "no-cache");
        let r = serve_static("/static/style.css", "0123456789ab", &headers);
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()[header::CACHE_CONTROL], "no-store", "another build's stamp is never cached");
        for path in ["/static/missing.css", "/static/icons", "/static/style.css/", "/static/index.html"] {
            let r = serve_static(path, "", &headers);
            assert_eq!(r.status(), StatusCode::NOT_FOUND);
            assert!(!r.headers().contains_key(header::CACHE_CONTROL));
        }
    }
}
