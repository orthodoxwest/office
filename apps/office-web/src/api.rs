//! The public read-only JSON API, for other sites to lay out the Office in their
//! own way; API.md is its reference. Resources hang from the civil date:
//! `/api/v1/days/{date}` and a month of them at `/api/v1/calendar/{year}/{month}`.
//! Paths carry a version, and a field once published keeps its name and meaning
//! within it; new fields and new resources beneath a day may be added.

use axum::body::Body;
use axum::http::{Method, Response, StatusCode, header};
use render_html::links::{calendar_link, hour_link};
use render_html::view::{CommemorationRow, DayRow};
use serde::Serialize;

use crate::Server;
use crate::handlers::Req;
use crate::http::{response, set};
use office::HOUR_NAMES;
use office::day::Day;

/// `GET /api/v1/calendar/{year}/{month}`.
#[derive(Debug, Serialize)]
struct MonthBody {
    year: i32,
    month: u32,
    days: Vec<ApiDay>,
}

/// One day of the ordo.
#[derive(Debug, Serialize)]
struct ApiDay {
    /// "2026-10-09".
    date: String,
    /// "Friday".
    weekday: String,
    /// The day's office: "St Denis and Companions, Martyrs".
    name: String,
    /// The ordo's abbreviation ("D", "Sd", "Fer") and its full name.
    rank: String,
    rank_name: String,
    /// The liturgical colour: "white", "red", "green", "violet", "rose" or "black".
    color: String,
    fast: bool,
    abstinence: bool,
    /// Feasts commemorated on the day, by name.
    commemorations: Vec<String>,
    /// Observances the ordo brackets "(Monastics & Oblates Only)".
    monastic: Vec<ApiMonastic>,
    lauds: ApiMajorHour,
    vespers: ApiMajorHour,
    /// The preces at Prime and the Little Hours.
    hours_preces: bool,
    /// Pages on this site for the day: the ordo row and each hour.
    links: ApiLinks,
}

#[derive(Debug, Serialize)]
struct ApiMonastic {
    name: String,
    rank: String,
    rank_name: String,
    /// Where its office is found, or empty.
    office: String,
}

/// Lauds or Vespers as the ordo digests it.
#[derive(Debug, Serialize)]
struct ApiMajorHour {
    /// The Benedictus or Magnificat antiphon's incipit.
    gospel_antiphon: String,
    preces: bool,
    suffrage: bool,
    commemorations: Vec<ApiCommemoration>,
    /// The ordo's precedence note ("Vespers of the following"), or empty. Vespers only.
    #[serde(skip_serializing_if = "String::is_empty")]
    note: String,
}

#[derive(Debug, Serialize)]
struct ApiCommemoration {
    name: String,
    /// The commemoration antiphon's incipit.
    incipit: String,
}

#[derive(Debug, Serialize)]
struct ApiLinks {
    calendar: String,
    lauds: String,
    prime: String,
    terce: String,
    sext: String,
    none: String,
    vespers: String,
    compline: String,
}

fn comms(rows: &[CommemorationRow]) -> Vec<ApiCommemoration> {
    rows.iter().map(|c| ApiCommemoration { name: c.name.clone(), incipit: c.incipit.clone() }).collect()
}

fn api_day(day: &Day, row: &DayRow, site: &str) -> ApiDay {
    let date = row.date_slug.clone();
    let weekday = day.date.weekday().name().to_string();
    let at = |slug: &str| format!("{site}{}", hour_link(slug, &date));
    let [lauds, prime, terce, sext, none, vespers, compline] = HOUR_NAMES.map(at);
    ApiDay {
        weekday,
        name: row.feast_name.clone(),
        rank: row.rank.clone(),
        rank_name: row.rank_full.clone(),
        color: row.color.clone(),
        fast: row.fast,
        abstinence: row.abstinence,
        commemorations: day.commemorations.iter().map(|c| c.name.clone()).collect(),
        monastic: row
            .monastic
            .iter()
            .map(|m| ApiMonastic {
                name: m.heading.clone(),
                rank: m.rank.clone(),
                rank_name: m.rank_full.clone(),
                office: m.office.clone(),
            })
            .collect(),
        lauds: ApiMajorHour {
            gospel_antiphon: row.benedictus_antiphon.clone(),
            preces: row.lauds_preces,
            suffrage: row.lauds_suffrage,
            commemorations: comms(&row.lauds_comms),
            note: String::new(),
        },
        vespers: ApiMajorHour {
            gospel_antiphon: row.magnificat_antiphon.clone(),
            preces: row.vespers_preces,
            suffrage: row.vespers_suffrage,
            commemorations: comms(&row.vespers_comms),
            note: row.vespers_note.clone(),
        },
        hours_preces: row.hours_preces,
        links: ApiLinks { calendar: format!("{site}{}", calendar_link(&date)), lauds, prime, terce, sext, none, vespers, compline },
        date,
    }
}

/// A JSON reply any site may read from its pages. The ordo for a date changes
/// only when a correction is deployed, so caches may hold it for an hour.
fn json(status: StatusCode, body: String) -> Response<Body> {
    let mut resp = response(status, body);
    set(&mut resp, header::CONTENT_TYPE, "application/json; charset=utf-8");
    set(&mut resp, header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
    set(&mut resp, header::CACHE_CONTROL, if status == StatusCode::OK { "public, max-age=3600" } else { "no-cache" });
    resp
}

fn error(status: StatusCode, message: &str) -> Response<Body> {
    json(status, serde_json::json!({ "error": message }).to_string())
}

fn year(s: &str) -> Option<i32> {
    s.parse().ok().filter(|y| s.bytes().all(|b| b.is_ascii_digit()) && s.len() == 4 && (1..=9999).contains(y))
}

fn month(s: &str) -> Option<u32> {
    s.parse().ok().filter(|m| s.bytes().all(|b| b.is_ascii_digit()) && s.len() == 2 && (1..=12).contains(m))
}

fn ok<T: Serialize>(body: &T) -> Response<Body> {
    match serde_json::to_string(body) {
        Ok(s) => json(StatusCode::OK, s),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

impl Server {
    pub(crate) fn api(&self, req: &Req) -> Response<Body> {
        if !matches!(*req.method, Method::GET | Method::HEAD) {
            let mut resp = error(StatusCode::METHOD_NOT_ALLOWED, "Use GET or HEAD.");
            set(&mut resp, header::ALLOW, "GET, HEAD");
            return resp;
        }
        let parts: Vec<&str> = req.path.trim_matches('/').split('/').collect();
        let (year, month, date) = match parts[..] {
            ["api", "v1", "calendar", y, m] => {
                let (Some(year), Some(month)) = (year(y), month(m)) else {
                    return error(StatusCode::NOT_FOUND, "Use /api/v1/calendar/YYYY/MM, with a four-digit year and a two-digit month.");
                };
                (year, month, None)
            }
            ["api", "v1", "days", date] => {
                let Some(d) = calendar::Date::parse(date) else {
                    return error(StatusCode::NOT_FOUND, "Use /api/v1/days/YYYY-MM-DD.");
                };
                (d.year(), d.month(), Some(d))
            }
            _ => return error(StatusCode::NOT_FOUND, "No such endpoint. See /api/v1/days/YYYY-MM-DD and /api/v1/calendar/YYYY/MM."),
        };
        if !crate::cache::offered_year(year) {
            return error(StatusCode::NOT_FOUND, "Year outside the offered calendar range.");
        }
        let entry = match self.cache.get(year) {
            Ok(entry) => entry,
            Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, &format!("error building calendar: {e}")),
        };
        let data = entry.month(month, &self.engine, self.cache.feasts());
        let start = calendar::Date::new(year, month as i32, 1).ordinal() as usize - 1;
        let mut days = entry.days[start..].iter().zip(&data.days).map(|(day, row)| api_day(day, row, req.site));
        match date {
            Some(d) => match days.nth(d.day() as usize - 1) {
                Some(day) => ok(&day),
                None => error(StatusCode::NOT_FOUND, "No such day."),
            },
            None => ok(&MonthBody { year, month, days: days.collect() }),
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, Uri};
    use serde_json::Value;
    use tower::ServiceExt;

    use super::*;
    use crate::test_server;

    fn get(path: &str) -> (StatusCode, HeaderMap, Value) {
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let request = axum::extract::Request::builder().uri(path.parse::<Uri>().unwrap()).body(Body::empty()).unwrap();
        let resp = runtime.block_on(test_server().router().oneshot(request)).unwrap();
        let (parts, body) = resp.into_parts();
        let bytes = runtime.block_on(axum::body::to_bytes(body, usize::MAX)).unwrap();
        (parts.status, parts.headers, serde_json::from_slice(&bytes).unwrap())
    }

    /// A month carries every day, each with its office and links back to the site.
    #[test]
    fn month_lists_each_day() {
        let (status, headers, body) = get("/api/v1/calendar/2026/12");
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*");
        assert!(headers[header::CONTENT_TYPE].to_str().unwrap().starts_with("application/json"));
        assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=3600");
        assert!(!headers.contains_key(header::ETAG));
        let days = body["days"].as_array().unwrap();
        assert_eq!(days.len(), 31);
        let christmas = &days[24];
        assert_eq!(christmas["date"], "2026-12-25");
        assert_eq!(christmas["weekday"], "Friday");
        assert!(christmas["name"].as_str().unwrap().contains("Nativity"), "{christmas}");
        assert_eq!(christmas["color"], "white");
        assert!(!christmas["lauds"]["gospel_antiphon"].as_str().unwrap().is_empty());
        assert!(christmas["links"]["vespers"].as_str().unwrap().ends_with("/vespers/2026-12-25"));
    }

    /// A day on its own is the same object as its entry in the month.
    #[test]
    fn day_matches_its_month_entry() {
        let (status, _, day) = get("/api/v1/days/2026-12-25");
        assert_eq!(status, StatusCode::OK);
        assert_eq!(day, get("/api/v1/calendar/2026/12").2["days"][24]);
    }

    #[tokio::test]
    async fn public_reads_use_compression_and_reject_writes() {
        let router = test_server().router();
        for method in [Method::GET, Method::HEAD, Method::POST] {
            let request = axum::extract::Request::builder()
                .method(&method)
                .uri("/api/v1/calendar/2026/12")
                .header(header::ACCEPT_ENCODING, "gzip")
                .body(Body::empty())
                .unwrap();
            let resp = router.clone().oneshot(request).await.unwrap();
            if method == Method::POST {
                assert_eq!(resp.status(), StatusCode::METHOD_NOT_ALLOWED);
                assert_eq!(resp.headers()[header::ALLOW], "GET, HEAD");
                assert_eq!(resp.headers()[header::CACHE_CONTROL], "no-cache");
            } else {
                assert_eq!(resp.status(), StatusCode::OK);
                assert_eq!(resp.headers()[header::CONTENT_ENCODING], "gzip");
                assert_eq!(resp.headers()[header::CACHE_CONTROL], "public, max-age=3600");
                assert_eq!(axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap().is_empty(), method == Method::HEAD);
            }
        }
    }

    #[test]
    fn day_commemorations_follow_the_civil_day() {
        let (status, _, day) = get("/api/v1/days/2026-10-09");
        assert_eq!(status, StatusCode::OK);
        assert_eq!(day["commemorations"], serde_json::json!(["Ss Denys, Rusticus & Eleutherius, Martyrs"]));
        assert_eq!(day, get("/api/v1/calendar/2026/10").2["days"][8]);
    }

    #[test]
    fn rejects_malformed_paths_and_unavailable_years() {
        for path in [
            "/api/v1/days/9999-12-31",
            "/api/v1/days/0001-01-01",
            "/api/v1/calendar/9999/12",
            "/api",
            "/api/",
            "/api/v1/calendar/2026/+1",
            "/api/v1/calendar/2026/13",
            "/api/v1/calendar/2026/9",
            "/api/v1/calendar/26/09",
            "/api/v1/calendar/2026",
            "/api/v1/days/2026-02-30",
            "/api/v1/days/2026-2-3",
            "/api/v1/days/2026-12-25/collect",
            "/api/v2/days/2026-12-25",
        ] {
            let (status, headers, body) = get(path);
            assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
            assert_eq!(headers[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*", "{path}");
            assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
            assert!(body["error"].is_string(), "{path}");
        }
    }
}
