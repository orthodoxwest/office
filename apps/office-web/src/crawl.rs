//! What search engines read before the pages: `robots.txt` and the sitemap.
//!
//! The sitemap lists the pages worth finding, all of them undated but the ordo: today's day and
//! hours, this year's ordo, the feast search and each feast's page, reminders, privacy and
//! about. Each dated day and hour is one link from those and carries `noindex` (see
//! `Chrome::noindex`), so the endless run of dates stays out of search results.

use axum::body::Body;
use axum::http::{Response, StatusCode, header};

use presentation::feast::FeastIndex;
use render_html::links::{calendar_year_link, feast_link, find_link};

use crate::http::{response, set};

/// The undated pages; the ordo's year is added per request.
const PAGES: [&str; 11] =
    ["/", "/lauds", "/prime", "/terce", "/sext", "/none", "/vespers", "/compline", "/reminders", "/privacy", "/about"];

/// Crawl everything a reader sees but the dated days and hours; skip the usage report, the
/// beacon and the reminder feed. A dated day or hour carries `noindex`, and there is one for
/// every day of the years offered, each composed for the asking, so a crawler is kept off them
/// rather than left to fetch them only to drop them: the undated `/lauds` and home stay open.
pub fn robots(site: &str) -> Response<Body> {
    let mut body =
        String::from("User-agent: *\nDisallow: /admin/\nDisallow: /api/\nDisallow: /preview/\nDisallow: /office.ics\nDisallow: /?date=\n");
    for hour in liturgy::HOUR_NAMES {
        body.push_str(&format!("Disallow: /{hour}/\nDisallow: /{hour}?date=\n"));
    }
    body.push_str(&format!("\nSitemap: {site}/sitemap.xml\n"));
    text(body, "text/plain; charset=utf-8")
}

/// `/calendar` itself only redirects to the month, so the sitemap names `year`'s ordo. The
/// search and every feast's page follow it.
pub fn sitemap(site: &str, year: i32, feasts: &FeastIndex) -> Response<Body> {
    let site = site.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut body =
        String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
    let feasts = feasts.entries().iter().map(|e| feast_link(&e.id));
    for page in PAGES.iter().map(|p| p.to_string()).chain([calendar_year_link(year), find_link("")]).chain(feasts) {
        body.push_str(&format!("  <url><loc>{site}{page}</loc></url>\n"));
    }
    body.push_str("</urlset>\n");
    text(body, "application/xml; charset=utf-8")
}

fn text(body: String, content_type: &str) -> Response<Body> {
    let mut resp = response(StatusCode::OK, body);
    set(&mut resp, header::CONTENT_TYPE, content_type);
    set(&mut resp, header::CACHE_CONTROL, "public, max-age=86400");
    resp
}
