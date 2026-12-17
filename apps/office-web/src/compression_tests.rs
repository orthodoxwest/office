//! Exercise the complete router, including Axum's final HEAD handling.
use std::io::Read as _;

use axum::body::{Body, Bytes, to_bytes};
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use tower::ServiceExt;

use crate::{Server, etag, pwa, test_server};

async fn fetch(method: Method, path: &str, accept: Option<&str>) -> (HeaderMap, Bytes) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(accept) = accept {
        request = request.header(header::ACCEPT_ENCODING, accept);
    }
    let response = test_server().router().oneshot(request.body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK, "{path}");
    let (parts, body) = response.into_parts();
    (parts.headers, to_bytes(body, usize::MAX).await.unwrap())
}

async fn get_and_head(path: &str, accept: Option<&str>) -> (HeaderMap, Bytes) {
    let (get, body) = fetch(Method::GET, path, accept).await;
    let (head, empty) = fetch(Method::HEAD, path, accept).await;
    assert!(empty.is_empty(), "{path}");
    for key in [header::CONTENT_ENCODING, header::CONTENT_LENGTH, header::CONTENT_TYPE, header::VARY, header::CACHE_CONTROL] {
        assert_eq!(head.get_all(&key), get.get_all(&key), "{path} {key} for {accept:?}");
    }
    (get, body)
}

fn decode(encoding: &str, bytes: &[u8]) -> Vec<u8> {
    let mut raw = Vec::new();
    match encoding {
        "br" => brotli::Decompressor::new(bytes, 4096).read_to_end(&mut raw).unwrap(),
        "gzip" => flate2::read::GzDecoder::new(bytes).read_to_end(&mut raw).unwrap(),
        _ => panic!("unexpected encoding {encoding}"),
    };
    raw
}

#[tokio::test]
async fn static_assets_negotiate_smaller_copies_of_the_stamped_bytes() {
    for name in ["style.css", "app.js", "fonts/eb-garamond-lyrics.nmet", "neuma.wasm"] {
        let path = pwa::asset_url(name);
        let raw = pwa::file(&format!("static/{name}")).unwrap();
        for (accept, encoding) in [
            (None, None),
            (Some("identity"), None),
            (Some("br;q=0, gzip;q=0"), None),
            (Some("gzip;q=0.5, identity"), None),
            (Some("br, gzip"), Some("br")),
            (Some("gzip, br"), Some("br")),
            (Some("gzip"), Some("gzip")),
            (Some("br;q=0, gzip"), Some("gzip")),
            (Some("BR ; Q = 0.009 , GZip ; q=0.01"), Some("gzip")),
            (Some("br;q=0, *"), Some("gzip")),
        ] {
            let (headers, bytes) = get_and_head(&path, accept).await;
            assert_eq!(headers[header::CONTENT_LENGTH], bytes.len().to_string());
            assert_eq!(headers[header::VARY], "Accept-Encoding");
            assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=31536000, immutable");
            assert_eq!(headers.get(header::CONTENT_ENCODING).map(|h| h.to_str().unwrap()), encoding, "{accept:?}");
            if let Some(encoding) = encoding {
                let limit = if name == "neuma.wasm" { raw.len() / 2 } else { raw.len() / 3 };
                assert!(bytes.len() < limit, "{name} {encoding}");
                assert!(decode(encoding, &bytes) == raw, "{name} {encoding}");
            } else {
                assert!(bytes == raw);
            }
        }
    }
}

#[tokio::test]
async fn fonts_and_raster_images_keep_their_original_bytes() {
    for name in ["fonts/eb-garamond-regular.woff2", "plaster.jpg", "leaf.png"] {
        let (headers, bytes) = get_and_head(&pwa::asset_url(name), Some("gzip, br")).await;
        assert!(!headers.contains_key(header::CONTENT_ENCODING));
        assert!(!headers.contains_key(header::VARY));
        assert!(bytes == pwa::file(&format!("static/{name}")).unwrap());
    }
}

#[tokio::test]
async fn painted_textures_are_stamped_in_both_css_formats_and_served_as_raw_webp() {
    let css = std::str::from_utf8(pwa::file("static/style.css").unwrap()).unwrap();
    for fallback in [
        "plaster.jpg",
        "plaster-panel.jpg",
        "plaster-wide.jpg",
        "plaster-soft.jpg",
        "plaster-wide-soft.jpg",
        "sky-wash.jpg",
        "leaf.png",
        "gild.png",
        "pigment.png",
        "tablet.png",
    ] {
        let (stem, ext) = fallback.rsplit_once('.').unwrap();
        let webp = format!("{stem}.webp");
        let mime = if ext == "jpg" { "image/jpeg" } else { "image/png" };
        let url = |name: &str| format!(r#"url("{name}?v={}")"#, pwa::stamp(&format!("static/{name}")).unwrap());
        let plain = url(fallback);
        let set = format!(r#"image-set({} type("image/webp"), {plain} type("{mime}"))"#, url(&webp));
        assert!(css.contains(&format!("{plain};")), "{fallback}");
        assert!(css.contains(&set), "{webp}");

        let (headers, bytes) = get_and_head(&pwa::asset_url(&webp), Some("gzip, br")).await;
        assert_eq!(headers[header::CONTENT_TYPE], "image/webp");
        assert!(!headers.contains_key(header::CONTENT_ENCODING));
        assert!(!headers.contains_key(header::VARY));
        assert!(bytes == pwa::file(&format!("static/{webp}")).unwrap());
    }
}

#[tokio::test]
async fn pages_json_and_the_generated_worker_compress_on_demand() {
    let marks = format!("/api/day-marks/{}", Server::local_year());
    for path in ["/", &marks, "/sw.js"] {
        let (plain, raw) = fetch(Method::GET, path, None).await;
        assert!(!plain.contains_key(header::CONTENT_ENCODING));
        for encoding in ["br", "gzip"] {
            let (headers, bytes) = get_and_head(path, Some(encoding)).await;
            assert_eq!(headers[header::CONTENT_ENCODING], encoding);
            assert_eq!(headers.get_all(header::VARY), plain.get_all(header::VARY));
            assert!(headers.get_all(header::VARY).iter().any(|v| v.as_bytes().eq_ignore_ascii_case(b"accept-encoding")));
            let decoded = decode(encoding, &bytes);
            assert!(bytes.len() < decoded.len());
            if path == "/" {
                assert!(headers.get_all(header::VARY).iter().any(|v| v == "Cookie"));
                // Home can change on the hour between requests. Its weak tag hashes the original HTML.
                assert!(headers[header::ETAG].to_str().unwrap().ends_with(&format!("-{}\"", etag::content(&decoded))));
            } else {
                assert!(decoded == raw, "{path} {encoding}");
            }
        }
    }
}
