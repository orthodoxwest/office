//! Conditional requests for the pages. A page's entity tag has two halves: its context and its
//! content.
//!
//! The context names everything a page is a function of: the build, its address, the reader's
//! cookies and the hour it is where the reader is (home's invitation turns with the hour, the
//! ordo and the hours mark today). A tag whose context is this request's is answered "not
//! modified" before the page is composed.
//!
//! The content is a digest of the page itself. A deploy changes every context, but most deploys
//! leave most pages as they were, so a copy held from an earlier build (the service worker's
//! fortnight of pages, carried into its new version) is answered "not modified" once the page is
//! composed and found the same: the reader's copy stays, and nothing is sent.

use std::hash::{DefaultHasher, Hash, Hasher};

use axum::body::Body;
use axum::http::{HeaderMap, Response, StatusCode, header};
use sha2::{Digest, Sha256};

use crate::http::{response, set};

/// The page's context. `now` is the reader's date and hour (`web_time::now_in`) and
/// `server_year` the server's own, which sets the years the date fields offer.
pub fn context(version: &str, site: &str, target: &str, headers: &HeaderMap, now: (calendar::Date, i8), server_year: i32) -> String {
    let mut h = DefaultHasher::new();
    (version, site, target, server_year).hash(&mut h);
    for cookies in headers.get_all(header::COOKIE) {
        cookies.as_bytes().hash(&mut h);
    }
    (now.0.year(), now.0.month(), now.0.day(), now.1).hash(&mut h);
    format!("{:016x}", h.finish())
}

/// A digest of the page's bytes, the same from one build to the next while they are.
pub fn content(body: &[u8]) -> String {
    Sha256::digest(body).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// The entity tag of a page with this context and content.
pub fn tag(context: &str, content: &str) -> String {
    format!("W/\"{context}-{content}\"")
}

/// The context and content halves of the tags the request's `If-None-Match` names.
fn held(headers: &HeaderMap) -> impl Iterator<Item = (String, String)> + '_ {
    headers.get_all(header::IF_NONE_MATCH).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(',')).filter_map(|t| {
        let opaque = t.trim().trim_start_matches("W/").trim_matches('"');
        let (context, content) = opaque.split_once('-')?;
        Some((context.to_string(), content.to_string()))
    })
}

/// The tag the request holds under this context, which names this build's page as it is.
pub fn held_in_context(headers: &HeaderMap, context: &str) -> Option<String> {
    held(headers).find(|(c, _)| c == context).map(|(c, body)| tag(&c, &body))
}

/// Whether the request holds a copy with this content, under any context.
pub fn holds_content(headers: &HeaderMap, content: &str) -> bool {
    held(headers).any(|(_, body)| body == content)
}

/// "Not modified", carrying the tag and the pages' revalidation rule and `Vary`.
pub fn not_modified(tag: &str) -> Response<Body> {
    let mut resp = response(StatusCode::NOT_MODIFIED, Body::empty());
    set(&mut resp, header::ETAG, tag);
    set(&mut resp, header::CACHE_CONTROL, "no-cache");
    // The compression layer skips empty bodies. Match the page's Vary on revalidation.
    set(&mut resp, header::VARY, "Cookie, Accept-Encoding");
    resp
}
