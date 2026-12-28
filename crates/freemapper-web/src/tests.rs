// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use axum::Router;
use axum::routing::{get, post};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const CSP: &str = "default-src 'self'; frame-ancestors 'none'";

#[derive(rust_embed::RustEmbed)]
#[folder = "tests/assets"]
struct Assets;

fn routes(prefix: &str, done: Arc<Notify>) -> Router {
    Router::new()
        .route(
            &format!("{prefix}/done"),
            get(move || {
                let done = Arc::clone(&done);
                async move {
                    done.notify_one();
                    "bye"
                }
            }),
        )
        .route(
            &format!("{prefix}/big"),
            post(|body: axum::body::Bytes| async move { body.len().to_string() })
                .layer(DefaultBodyLimit::max(4096)),
        )
        .route(&format!("{prefix}/ping"), get(|| async { "pong" }))
        .route(
            &format!("{prefix}/echo"),
            post(|body: String| async move { body }),
        )
        .route(
            &format!("{prefix}/asset/{{*path}}"),
            get(
                |axum::extract::Path(path): axum::extract::Path<String>| async move {
                    embedded::<Assets>(&path)
                },
            ),
        )
        .route(
            &format!("{prefix}/cached"),
            get(|| async { ([("cache-control", "max-age=60")], "x") }),
        )
}

async fn start(strict_post: bool) -> LocalServer {
    start_with(ServeOptions {
        strict_post,
        ..ServeOptions::new(CSP)
    })
    .await
}

async fn start_with(options: ServeOptions) -> LocalServer {
    serve(routes, options).await.expect("serve")
}

fn port_of(server: &LocalServer) -> u16 {
    server
        .url
        .rsplit(':')
        .next()
        .and_then(|rest| rest.split('/').next())
        .and_then(|p| p.parse().ok())
        .expect("port in url")
}

struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Reply {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

/// One raw HTTP/1.1 request; `headers` are sent as given, so a test can set any `Host`.
async fn request(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Reply {
    request_at(Ipv4Addr::LOCALHOST, port, method, path, headers, body).await
}

/// [`request`] to a server on another address.
async fn request_at(
    address: Ipv4Addr,
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Reply {
    let mut text = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    text.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    let mut stream = TcpStream::connect((address, port)).await.expect("connect");
    stream.write_all(text.as_bytes()).await.expect("write");
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.expect("read");
    let raw = String::from_utf8_lossy(&raw).into_owned();
    let (head, body) = raw.split_once("\r\n\r\n").expect("response head");
    let mut lines = head.lines();
    let status = lines
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .and_then(|s| s.parse().ok())
        .expect("status");
    let headers = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_ascii_lowercase(), v.trim().to_string()))
        .collect();
    Reply {
        status,
        headers,
        body: body.to_string(),
    }
}

fn host(port: u16) -> String {
    format!("127.0.0.1:{port}")
}

fn origin(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

async fn get_ping(server: &LocalServer, host_header: &str) -> Reply {
    let port = port_of(server);
    let path = format!("/{}/ping", server.token);
    request(port, "GET", &path, &[("Host", host_header)], "").await
}

async fn post_echo(server: &LocalServer, origin_header: Option<&str>, content_type: &str) -> Reply {
    let port = port_of(server);
    let path = format!("/{}/echo", server.token);
    let host = host(port);
    let mut headers = vec![("Host", host.as_str()), ("Content-Type", content_type)];
    if let Some(origin) = origin_header {
        headers.push(("Origin", origin));
    }
    request(port, "POST", &path, &headers, "hi").await
}

#[tokio::test]
async fn token_is_32_hex_digits() {
    let server = start(false).await;
    assert_eq!(server.token.len(), 32);
    assert!(
        server
            .token
            .chars()
            .all(|c| matches!(c, '0'..='9' | 'a'..='f'))
    );
}

#[tokio::test]
async fn url_is_127_0_0_1_with_token() {
    let server = start(false).await;
    let port = port_of(&server);
    assert_ne!(port, 0);
    assert_eq!(
        server.url,
        format!("http://127.0.0.1:{port}/{}/", server.token)
    );
}

#[tokio::test]
async fn foreign_host_is_403() {
    let server = start(false).await;
    let port = port_of(&server);
    let reply = get_ping(&server, &format!("evil.example:{port}")).await;
    assert_eq!(reply.status, 403);
    assert_eq!(get_ping(&server, "127.0.0.1").await.status, 403);
}

#[tokio::test]
async fn localhost_host_is_allowed() {
    let server = start(false).await;
    let port = port_of(&server);
    let reply = get_ping(&server, &format!("localhost:{port}")).await;
    assert_eq!(reply.status, 200);
    assert_eq!(reply.body, "pong");
    assert_eq!(get_ping(&server, &host(port)).await.status, 200);
}

#[tokio::test]
async fn post_without_origin_is_403() {
    let server = start(true).await;
    let reply = post_echo(&server, None, "application/json").await;
    assert_eq!(reply.status, 403);
}

#[tokio::test]
async fn post_with_foreign_origin_is_403() {
    let server = start(true).await;
    let reply = post_echo(&server, Some("http://evil.example"), "application/json").await;
    assert_eq!(reply.status, 403);
    // Without strict_post a foreign Origin is refused too: it is sent, so it must match.
    let loose = start(false).await;
    let reply = post_echo(&loose, Some("http://evil.example"), "application/json").await;
    assert_eq!(reply.status, 403);
}

#[tokio::test]
async fn form_post_is_403() {
    let server = start(true).await;
    let origin = origin(port_of(&server));
    for content_type in [
        "application/x-www-form-urlencoded",
        "text/plain",
        "multipart/form-data; boundary=x",
    ] {
        let reply = post_echo(&server, Some(&origin), content_type).await;
        assert_eq!(reply.status, 403, "{content_type}");
    }
}

#[tokio::test]
async fn strict_post_allows_json_and_octet_stream() {
    let server = start(true).await;
    let origin = origin(port_of(&server));
    for content_type in [
        "application/json",
        "application/json; charset=utf-8",
        "application/octet-stream",
    ] {
        let reply = post_echo(&server, Some(&origin), content_type).await;
        assert_eq!(reply.status, 200, "{content_type}");
        assert_eq!(reply.body, "hi");
    }
}

#[tokio::test]
async fn strict_post_off_allows_form_post() {
    let server = start(false).await;
    let origin = origin(port_of(&server));
    let reply = post_echo(&server, None, "application/x-www-form-urlencoded").await;
    assert_eq!(reply.status, 200);
    let reply = post_echo(&server, Some(&origin), "text/plain").await;
    assert_eq!(reply.status, 200);
}

#[tokio::test]
async fn wrong_token_is_404() {
    let server = start(false).await;
    let port = port_of(&server);
    let wrong = "0".repeat(32);
    let path = format!("/{wrong}/ping");
    let reply = request(port, "GET", &path, &[("Host", &host(port))], "").await;
    assert_eq!(reply.status, 404);
    let reply = request(port, "GET", "/ping", &[("Host", &host(port))], "").await;
    assert_eq!(reply.status, 404);
}

#[tokio::test]
async fn headers_are_set() {
    let server = start(false).await;
    let port = port_of(&server);
    let reply = get_ping(&server, &host(port)).await;
    assert_eq!(reply.header("cache-control"), Some("no-store"));
    assert_eq!(reply.header("content-security-policy"), Some(CSP));
    assert_eq!(reply.header("x-frame-options"), Some("DENY"));
    assert_eq!(reply.header("referrer-policy"), Some("no-referrer"));
    assert_eq!(reply.header("x-content-type-options"), Some("nosniff"));
}

#[tokio::test]
async fn handler_cache_control_is_kept() {
    let server = start(false).await;
    let port = port_of(&server);
    let path = format!("/{}/cached", server.token);
    let reply = request(port, "GET", &path, &[("Host", &host(port))], "").await;
    assert_eq!(reply.header("cache-control"), Some("max-age=60"));
}

#[tokio::test]
async fn bind_error_names_the_port() {
    let first = start(false).await;
    let port = port_of(&first);
    let error = serve(
        routes,
        ServeOptions {
            port,
            ..ServeOptions::new(CSP)
        },
    )
    .await
    .expect_err("port is taken");
    assert!(matches!(error, WebError::Bind { port: p, .. } if p == port));
    assert!(error.to_string().contains(&port.to_string()));
}

#[tokio::test]
async fn shutdown_ends_finished() {
    let server = start(false).await;
    let notify = server.shutdown();
    notify.notify_one();
    let done = tokio::time::timeout(Duration::from_secs(5), server.finished())
        .await
        .expect("finished returns after shutdown");
    done.expect("clean end");
}

async fn asset(server: &LocalServer, name: &str) -> Reply {
    let port = port_of(server);
    let path = format!("/{}/asset/{name}", server.token);
    request(port, "GET", &path, &[("Host", &host(port))], "").await
}

#[tokio::test]
async fn embedded_sets_content_types() {
    let server = start(false).await;
    for (name, content_type) in [
        ("page.html", "text/html; charset=utf-8"),
        ("app.js", "text/javascript; charset=utf-8"),
        ("style.css", "text/css; charset=utf-8"),
        ("icon.svg", "image/svg+xml; charset=utf-8"),
        ("data.json", "application/json; charset=utf-8"),
        ("hello.txt", "text/plain; charset=utf-8"),
        ("pixel.png", "image/png"),
        ("pixel.webp", "image/webp"),
    ] {
        let reply = asset(&server, name).await;
        assert_eq!(reply.status, 200, "{name}");
        assert_eq!(reply.header("content-type"), Some(content_type), "{name}");
    }
    assert_eq!(asset(&server, "hello.txt").await.body, "hello\n");
    assert_eq!(asset(&server, "nope.js").await.status, 404);
}

#[test]
fn embedded_refuses_odd_paths() {
    for path in [
        "",
        "/page.html",
        "/etc/passwd",
        "..",
        "../page.html",
        "a/../page.html",
        "a/..",
        "..\\page.html",
        "a\\page.html",
        "page.html\0",
        "C:/page.html",
        "C:page.html",
    ] {
        assert_eq!(
            embedded::<Assets>(path).status(),
            StatusCode::NOT_FOUND,
            "{path:?}"
        );
    }
    assert_eq!(embedded::<Assets>("page.html").status(), StatusCode::OK);
}

#[tokio::test]
async fn done_route_stops_the_server() {
    let server = start(false).await;
    let port = port_of(&server);
    let path = format!("/{}/done", server.token);
    let reply = request(port, "GET", &path, &[("Host", &host(port))], "").await;
    assert_eq!(reply.body, "bye");
    tokio::time::timeout(Duration::from_secs(5), server.finished())
        .await
        .expect("finished returns after the route notified")
        .expect("clean end");
}

#[tokio::test]
async fn shutdown_with_an_open_idle_connection() {
    let server = start(false).await;
    let port = port_of(&server);
    let _idle = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connect");
    let mut kept = TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connect");
    let text = format!(
        "GET /{}/ping HTTP/1.1\r\nHost: {}\r\n\r\n",
        server.token,
        host(port)
    );
    kept.write_all(text.as_bytes()).await.expect("write");
    let mut buffer = [0u8; 1024];
    let _ = kept.read(&mut buffer).await.expect("read");
    server.shutdown().notify_one();
    tokio::time::timeout(Duration::from_secs(5), server.finished())
        .await
        .expect("finished returns with open connections")
        .expect("clean end");
}

#[tokio::test]
async fn strict_post_bodyless_without_content_type_is_403() {
    let server = start(true).await;
    let port = port_of(&server);
    let path = format!("/{}/echo", server.token);
    let (host, origin) = (host(port), origin(port));
    let headers = [("Host", host.as_str()), ("Origin", origin.as_str())];
    let reply = request(port, "POST", &path, &headers, "").await;
    assert_eq!(reply.status, 403);
    let with_type = [headers[0], headers[1], ("Content-Type", "application/json")];
    let reply = request(port, "POST", &path, &with_type, "").await;
    assert_eq!(reply.status, 200);
}

#[test]
fn default_max_body_is_one_mebibyte() {
    assert_eq!(ServeOptions::new(CSP).max_body, 1024 * 1024);
    assert_eq!(DEFAULT_MAX_BODY, 1_048_576);
}

#[tokio::test]
async fn body_over_max_body_is_413_and_route_override_wins() {
    let server = start_with(ServeOptions {
        max_body: 1024,
        ..ServeOptions::new(CSP)
    })
    .await;
    let port = port_of(&server);
    let host = host(port);
    let headers = [("Host", host.as_str())];
    let echo = format!("/{}/echo", server.token);
    let big = format!("/{}/big", server.token);
    let ok = "a".repeat(1024);
    let over = "a".repeat(1025);
    assert_eq!(
        request(port, "POST", &echo, &headers, &ok).await.status,
        200
    );
    assert_eq!(
        request(port, "POST", &echo, &headers, &over).await.status,
        413
    );
    // The route's own, larger limit replaces the shell's.
    let reply = request(port, "POST", &big, &headers, &"a".repeat(3000)).await;
    assert_eq!(reply.status, 200);
    assert_eq!(reply.body, "3000");
    let reply = request(port, "POST", &big, &headers, &"a".repeat(5000)).await;
    assert_eq!(reply.status, 413);
}

#[tokio::test]
async fn duplicate_host_or_origin_is_403() {
    let server = start(false).await;
    let port = port_of(&server);
    let path = format!("/{}/ping", server.token);
    let good = host(port);
    let reply = request(
        port,
        "GET",
        &path,
        &[("Host", &good), ("Host", "evil.example")],
        "",
    )
    .await;
    assert_eq!(reply.status, 403);
    let reply = request(port, "GET", &path, &[], "").await;
    assert_eq!(reply.status, 403, "no Host at all");
    let o = origin(port);
    let reply = request(
        port,
        "GET",
        &path,
        &[("Host", &good), ("Origin", &o), ("Origin", &o)],
        "",
    )
    .await;
    assert_eq!(reply.status, 403);
    let reply = request(port, "GET", &path, &[("Host", &good), ("Origin", &o)], "").await;
    assert_eq!(reply.status, 200);
}

#[tokio::test]
async fn origin_null_and_odd_hosts_are_403() {
    let server = start(false).await;
    let port = port_of(&server);
    let path = format!("/{}/ping", server.token);
    let good = host(port);
    for method in ["GET", "OPTIONS"] {
        let reply = request(
            port,
            method,
            &path,
            &[("Host", &good), ("Origin", "null")],
            "",
        )
        .await;
        assert_eq!(reply.status, 403, "{method}");
    }
    let upper = origin(port).to_uppercase();
    let reply = request(
        port,
        "GET",
        &path,
        &[("Host", &good), ("Origin", &upper)],
        "",
    )
    .await;
    assert_eq!(reply.status, 403);
    for odd in [
        format!("LOCALHOST:{port}"),
        format!("localhost.:{port}"),
        format!("[::1]:{port}"),
        format!("a@127.0.0.1:{port}"),
        "127.0.0.1:1".to_string(),
    ] {
        assert_eq!(get_ping(&server, &odd).await.status, 403, "{odd}");
    }
}

#[tokio::test]
async fn foreign_host_on_unknown_path_is_403_with_headers() {
    let server = start(false).await;
    let port = port_of(&server);
    let reply = request(
        port,
        "GET",
        "/nothing/here",
        &[("Host", "evil.example")],
        "",
    )
    .await;
    assert_eq!(reply.status, 403);
    assert_eq!(reply.header("content-security-policy"), Some(CSP));
    assert_eq!(reply.header("x-content-type-options"), Some("nosniff"));
}

#[tokio::test]
async fn sec_fetch_site_cross_site_is_403() {
    let server = start(false).await;
    let port = port_of(&server);
    let path = format!("/{}/ping", server.token);
    let good = host(port);
    for (site, status) in [("cross-site", 403), ("same-origin", 200), ("none", 200)] {
        let headers = [("Host", good.as_str()), ("Sec-Fetch-Site", site)];
        assert_eq!(
            request(port, "GET", &path, &headers, "").await.status,
            status,
            "{site}"
        );
    }
}

#[tokio::test]
async fn bad_csp_is_an_error_not_a_panic() {
    let error = serve(routes, ServeOptions::new("default-src 'self'\nx"))
        .await
        .expect_err("line break in header value");
    assert!(matches!(error, WebError::BadCsp));
}

#[tokio::test]
async fn debug_does_not_print_the_token() {
    let server = start(false).await;
    let text = format!("{server:?}");
    assert!(!text.contains(&server.token));
}

#[test]
fn open_browser_refuses_foreign_urls() {
    for url in [
        "https://evil.example/",
        "http://localhost:1/",
        "-x",
        "http://127.0.0.1:1/ & calc",
    ] {
        let error = open_browser(url).expect_err(url);
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput, "{url}");
    }
}

#[test]
fn tokens_are_unique() {
    let tokens: std::collections::HashSet<String> =
        (0..100).map(|_| token().expect("token")).collect();
    assert_eq!(tokens.len(), 100);
}

// --- Suite assets (ADR 0030) ---

const SUITE_FILES: [(&str, &str); 11] = [
    ("suite.css", "text/css; charset=utf-8"),
    ("suite-signage.css", "text/css; charset=utf-8"),
    ("icons/chevron.svg", "image/svg+xml; charset=utf-8"),
    ("icons/chevron-light.svg", "image/svg+xml; charset=utf-8"),
    ("icons/error.svg", "image/svg+xml; charset=utf-8"),
    ("icons/info.svg", "image/svg+xml; charset=utf-8"),
    ("icons/warning.svg", "image/svg+xml; charset=utf-8"),
    ("api.js", "text/javascript; charset=utf-8"),
    ("texts.js", "text/javascript; charset=utf-8"),
    ("status.js", "text/javascript; charset=utf-8"),
    ("tree.js", "text/javascript; charset=utf-8"),
];

async fn get_path(server: &LocalServer, path: &str, host_header: &str) -> Reply {
    request(port_of(server), "GET", path, &[("Host", host_header)], "").await
}

#[tokio::test]
async fn suite_files_are_served_below_the_token_with_type_and_headers() {
    let server = start(true).await;
    let host = host(port_of(&server));
    for (name, content_type) in SUITE_FILES {
        let reply = get_path(&server, &format!("/{}/suite/{name}", server.token), &host).await;
        assert_eq!(reply.status, 200, "{name}");
        assert_eq!(reply.header("content-type"), Some(content_type), "{name}");
        assert_eq!(reply.header("content-security-policy"), Some(CSP), "{name}");
        assert_eq!(reply.header("x-content-type-options"), Some("nosniff"));
        assert_eq!(reply.header("referrer-policy"), Some("no-referrer"));
        assert_eq!(reply.header("x-frame-options"), Some("DENY"));
        assert_eq!(reply.header("cache-control"), Some("no-store"));
        assert!(!reply.body.is_empty(), "{name}");
    }
}

#[tokio::test]
async fn an_app_without_routes_gets_the_suite_files() {
    let server = serve(|_, _| Router::new(), ServeOptions::new(CSP))
        .await
        .expect("serve");
    let host = host(port_of(&server));
    let reply = get_path(&server, &format!("/{}/suite/api.js", server.token), &host).await;
    assert_eq!(reply.status, 200);
    assert!(reply.body.contains("X-Freemapper-Revision"));
}

#[tokio::test]
async fn a_suite_path_outside_the_list_is_404() {
    let server = start(false).await;
    let host = host(port_of(&server));
    let token = &server.token;
    for path in [
        format!("/{token}/suite/missing.js"),
        format!("/{token}/suite/"),
        format!("/{token}/suite"),
        format!("/{token}/suite/../Cargo.toml"),
        format!("/{token}/suite/%2e%2e/Cargo.toml"),
        format!("/{token}/suite/%2fetc%2fpasswd"),
        format!("/{token}/suite/SUITE.CSS"),
        format!("/{token}/suite/suite.css/x"),
    ] {
        let reply = get_path(&server, &path, &host).await;
        assert_eq!(reply.status, 404, "{path}");
        assert_eq!(reply.header("x-content-type-options"), Some("nosniff"));
    }
}

#[tokio::test]
async fn suite_files_need_the_token_and_the_host() {
    let server = start(false).await;
    let port = port_of(&server);
    let good = host(port);
    let wrong = format!("/{}/suite/suite.css", "0".repeat(32));
    assert_eq!(get_path(&server, &wrong, &good).await.status, 404);
    assert_eq!(
        get_path(&server, "/suite/suite.css", &good).await.status,
        404
    );
    let path = format!("/{}/suite/suite.css", server.token);
    let reply = get_path(&server, &path, &format!("evil.example:{port}")).await;
    assert_eq!(reply.status, 403);
}

#[tokio::test]
async fn suite_files_refuse_a_post() {
    let server = start(true).await;
    let port = port_of(&server);
    let path = format!("/{}/suite/suite.css", server.token);
    let host = host(port);
    let origin = origin(port);
    let headers = [
        ("Host", host.as_str()),
        ("Origin", origin.as_str()),
        ("Content-Type", "application/json"),
    ];
    let reply = request(port, "POST", &path, &headers, "{}").await;
    assert_eq!(reply.status, 405);
}

// --- Revision, stale and refused (ADR 0030) ---

/// freemapper-courseplan's `sync::base::fnv1a64`, copied as the cross-check.
fn courseplan_fnv1a64(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

#[test]
fn revision_matches_the_published_fnv1a64_values() {
    assert_eq!(revision(b""), "cbf29ce484222325");
    assert_eq!(revision(b"a"), "af63dc4c8601ec8c");
    assert_eq!(revision(b"foobar"), "85944171f73967e8");
}

#[test]
fn revision_is_courseplans_fnv1a64() {
    let long: Vec<u8> = (0..=255u8).cycle().take(10_000).collect();
    for bytes in [
        &b""[..],
        b"\0",
        b"[event]\nname = \"x\"\n",
        "Größe".as_bytes(),
        &long,
    ] {
        let ours = revision(bytes);
        assert_eq!(ours, courseplan_fnv1a64(bytes));
        assert_eq!(ours.len(), 16);
        assert!(
            ours.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
            "{ours}"
        );
    }
}

#[test]
fn revision_header_is_lower_case() {
    assert_eq!(REVISION_HEADER, "x-freemapper-revision");
    assert!(axum::http::HeaderName::from_static(REVISION_HEADER) == "X-Freemapper-Revision");
}

async fn parts(response: Response) -> (u16, String, String) {
    let status = response.status().as_u16();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    (
        status,
        content_type,
        String::from_utf8(bytes.to_vec()).expect("utf-8"),
    )
}

#[tokio::test]
async fn stale_is_409_with_the_sentence_and_the_current_revision() {
    let (status, content_type, body) =
        parts(stale("af63dc4c8601ec8c", "The file changed meanwhile.")).await;
    assert_eq!(status, 409);
    assert_eq!(content_type, "application/json");
    assert_eq!(
        body,
        r#"{"error":"The file changed meanwhile.","revision":"af63dc4c8601ec8c"}"#
    );
}

#[tokio::test]
async fn stale_escapes_its_json_strings() {
    let (_, _, body) = parts(stale("a\"b", "Zeile 1\nZeile \\2\t\u{1}ß")).await;
    assert_eq!(
        body,
        r#"{"error":"Zeile 1\nZeile \\2\t\u0001ß","revision":"a\"b"}"#
    );
}

#[tokio::test]
async fn refused_is_422_with_the_sentence_as_plain_text() {
    let (status, content_type, body) =
        parts(refused("Ein Posten liegt außerhalb der Karte.")).await;
    assert_eq!(status, 422);
    assert_eq!(content_type, "text/plain; charset=utf-8");
    assert_eq!(body, "Ein Posten liegt außerhalb der Karte.");
}

// --- Language of the page texts (ADR 0030) ---

#[test]
fn a_fixed_language_wins() {
    assert_eq!(texts_language(Some("de"), Some("en-US,en")), "de");
    assert_eq!(texts_language(Some("en"), Some("de-DE,de")), "en");
    assert_eq!(texts_language(Some("DE"), None), "de");
    assert_eq!(texts_language(Some("de-AT"), Some("en")), "de");
}

#[test]
fn a_fixed_language_other_than_de_or_en_is_ignored() {
    assert_eq!(texts_language(Some("fr"), Some("de")), "de");
    assert_eq!(texts_language(Some(""), Some("de")), "de");
    assert_eq!(texts_language(Some("fr"), None), "en");
}

#[test]
fn accept_language_picks_de_or_en_by_q_value() {
    let cases = [
        ("de-DE,de;q=0.9,en;q=0.8", "de"),
        ("en-US,en;q=0.9,de;q=0.8", "en"),
        ("fr-FR, de;q=0.5, en;q=0.7", "en"),
        ("fr, en;q=0.2, de;q=0.9", "de"),
        // Equal q: the first in the header.
        ("fr, de;q=0.5, en;q=0.5", "de"),
        ("en;q=0.5, de;q=0.5", "en"),
        ("de-DE", "de"),
        ("DE-de", "de"),
        ("de_DE", "de"),
        ("  de-DE ; q=0.9 , fr", "de"),
        ("de;q=1.0", "de"),
        ("de;Q=0.4,en;q=0.3", "de"),
        ("nl, de-CH;q=0.3", "de"),
        // q=0 means "not wanted".
        ("de;q=0, en;q=0.1", "en"),
        ("de;q=0.000", "en"),
    ];
    for (header, want) in cases {
        assert_eq!(texts_language(None, Some(header)), want, "{header}");
    }
}

#[test]
fn accept_language_wildcard_garbage_and_empty_give_english() {
    for header in [
        "*",
        "",
        " ",
        ",,,",
        ";;;",
        "!!!",
        "fr-FR,fr;q=0.9",
        "deu",
        "english",
        "de;q=abc",
        "de;q=2",
        "de;q=-1",
        "de;q=NaN",
        "de;q=",
        "\u{e4}\u{f6}",
    ] {
        assert_eq!(texts_language(None, Some(header)), "en", "{header:?}");
    }
    assert_eq!(texts_language(None, None), "en");
}

#[test]
fn accept_language_wildcard_does_not_hide_a_listed_language() {
    assert_eq!(texts_language(None, Some("*, de;q=0.5")), "de");
    assert_eq!(texts_language(None, Some("fr, *;q=0.5")), "en");
}

// --- Page rules (ADR 0030) ---

const CLEAN_PAGE: &str = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title data-text="page-title"></title>
  <link rel="icon" href="data:,">
  <link rel="stylesheet" href="suite/suite.css">
  <script type="module" src="assets/main.js"></script>
  <!-- <script>alert(1)</script> <a onclick="x"> -->
</head>
<body class="frame">
  <p data-on="x" aria-controls="y">Click on = here, or onward.</p>
  <img src="https://tiles.example/1.png" alt="">
  <button type="button" data-text="page-run"></button>
</body>
</html>
"#;
const CLEAN_CSS: &str = "@import \"base.css\";\n.a { background: url(img/a.png); }\n.b { background: url('data:image/png;base64,AA'); }\n";
const CLEAN_JS: &str = "import { get } from \"../suite/api.js\";\nimport './side.js';\nexport { t } from './texts.js';\nconst x = Array.from([1]);\nconst m = await import(\"./lazy.js\");\n";

fn check(files: &[(&str, &str)], budget: usize) -> Result<(), Vec<String>> {
    let files: Vec<(&str, &[u8])> = files.iter().map(|(n, c)| (*n, c.as_bytes())).collect();
    check_page_rules(&files, budget)
}

fn problems(files: &[(&str, &str)]) -> Vec<String> {
    check(files, usize::MAX).expect_err("problems")
}

#[test]
fn a_clean_page_passes() {
    let files = [
        ("index.html", CLEAN_PAGE),
        ("app.css", CLEAN_CSS),
        ("main.js", CLEAN_JS),
        ("pixel.png", "\u{89}PNG javascript"),
    ];
    assert_eq!(check(&files, usize::MAX), Ok(()));
}

#[test]
fn inline_scripts_and_handlers_are_reported() {
    for page in [
        "<script>alert(1)</script>",
        "<SCRIPT type=\"module\">import './a.js';</SCRIPT>",
        "<script\ntype=module>x</script>",
    ] {
        let found = problems(&[("index.html", page)]);
        assert!(
            found.iter().any(|p| p.contains("inline script")),
            "{page}: {found:?}"
        );
    }
    for page in [
        "<button onclick=\"go()\">x</button>",
        "<body ONLOAD = 'go()'>",
        "<img src=a.png onerror=go()>",
        "<a href=\"x\"\n   onmouseover=\"go()\">x</a>",
    ] {
        let found = problems(&[("index.html", page)]);
        assert!(
            found.iter().any(|p| p.contains("inline handler")),
            "{page}: {found:?}"
        );
    }
    let found = problems(&[("icon.svg", "<svg><circle onload=\"x\"/></svg>")]);
    assert!(
        found
            .iter()
            .any(|p| p.contains("icon.svg") && p.contains("inline handler"))
    );
}

#[test]
fn javascript_urls_are_reported_in_every_text_file() {
    for (name, content) in [
        ("index.html", "<a href=\"JavaScript:go()\">x</a>"),
        ("app.css", ".a { background: url(javascript:go()); }"),
        ("main.js", "location.href = 'javascript:void 0';"),
    ] {
        let found = problems(&[(name, content)]);
        assert!(
            found
                .iter()
                .any(|p| p.contains(name) && p.contains("javascript:")),
            "{name}: {found:?}"
        );
    }
}

#[test]
fn network_sources_are_reported() {
    let cases = [
        (
            "index.html",
            "<script src=\"https://cdn.example/x.js\"></script>",
        ),
        ("index.html", "<script src=//cdn.example/x.js></script>"),
        (
            "index.html",
            "<link rel=\"stylesheet\" href=\"HTTP://cdn.example/x.css\">",
        ),
        (
            "index.html",
            "<style>@import url(https://fonts.example/a.css);</style>",
        ),
        ("app.css", "@import \"https://fonts.example/a.css\";"),
        ("app.css", "@import url( 'http://fonts.example/a.css' );"),
        (
            "app.css",
            "@font-face { src: url(\"//fonts.example/a.woff2\"); }",
        ),
        (
            "app.css",
            ".a { background: URL(https://img.example/a.png); }",
        ),
        ("main.js", "import { x } from \"https://cdn.example/x.js\";"),
        ("main.js", "import 'http://cdn.example/x.js';"),
        ("main.js", "export * from '//cdn.example/x.js';"),
        (
            "main.js",
            "const m = await import( \"https://cdn.example/x.js\" );",
        ),
    ];
    for (name, content) in cases {
        let found = problems(&[(name, content)]);
        assert!(
            found
                .iter()
                .any(|p| p.contains(name) && p.contains("network")),
            "{content}: {found:?}"
        );
    }
}

#[test]
fn the_budget_counts_every_file() {
    let files = [("a.js", "12345"), ("b.png", "67890")];
    assert_eq!(check(&files, 10), Ok(()));
    let found = check(&files, 9).expect_err("over budget");
    assert_eq!(found.len(), 1);
    assert!(
        found[0].contains("10") && found[0].contains('9'),
        "{found:?}"
    );
}

#[test]
fn every_problem_is_reported() {
    let files = [
        (
            "index.html",
            "<script>x</script><a onclick=\"y\" href=\"javascript:z\">",
        ),
        ("main.js", "import 'https://cdn.example/x.js';"),
    ];
    let found = check(&files, 1).expect_err("problems");
    assert_eq!(found.len(), 5, "{found:?}");
}

#[test]
fn the_suite_assets_keep_the_page_rules() {
    let assets = suite_assets();
    let mut names: Vec<&str> = assets.iter().map(|(name, _)| name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "api.js",
            "icons/chevron-light.svg",
            "icons/chevron.svg",
            "icons/error.svg",
            "icons/info.svg",
            "icons/warning.svg",
            "status.js",
            "suite-signage.css",
            "suite.css",
            "texts.js",
            "tree.js"
        ]
    );
    let files: Vec<(&str, &[u8])> = assets
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();
    assert_eq!(check_page_rules(&files, 40 * 1024), Ok(()));
}

#[test]
fn the_signage_look_changes_nothing_without_its_class() {
    let css = suite_assets()
        .into_iter()
        .find(|(name, _)| name == "suite-signage.css")
        .map(|(_, bytes)| String::from_utf8(bytes).expect("utf-8"))
        .expect("suite-signage.css");
    let mut rules = String::new();
    let mut rest = css.as_str();
    while let Some((before, after)) = rest.split_once("/*") {
        rules.push_str(before);
        rest = after.split_once("*/").expect("comment ends").1;
    }
    rules.push_str(rest);
    let mut selectors = 0;
    for line in rules.lines().map(str::trim).filter(|l| l.contains('{')) {
        if line.starts_with("@media") {
            continue;
        }
        let list = line.split('{').next().expect("selector list");
        for selector in list.split(',').map(str::trim) {
            selectors += 1;
            assert!(
                selector.starts_with("body.frame.signage") || selector.starts_with(".signage "),
                "not scoped to the class: {selector}"
            );
        }
    }
    assert!(selectors > 20, "{selectors}");
}

#[test]
fn text_on_the_accent_has_its_own_token_in_both_modes() {
    let css = suite_assets()
        .into_iter()
        .find(|(name, _)| name == "suite.css")
        .map(|(_, bytes)| String::from_utf8(bytes).expect("utf-8"))
        .expect("suite.css");
    let (light, dark) = css
        .split_once("prefers-color-scheme: dark")
        .expect("dark block");
    assert!(light.contains("--on-accent: #ffffff;"), "light");
    assert!(dark.contains("--on-accent: #1c1c1e;"), "dark");
    assert!(
        css.contains("background: var(--accent)") && css.contains("color: var(--on-accent)"),
        "a filled primary button uses both"
    );
}

#[test]
fn each_suite_script_says_where_it_comes_from() {
    for (name, bytes) in suite_assets() {
        if name.ends_with(".svg") {
            continue;
        }
        let text = String::from_utf8(bytes).expect("utf-8");
        let head: String = text.lines().take(3).collect::<Vec<_>>().join("\n");
        assert!(head.contains("ADR 0030"), "{name}: {head}");
        if name.ends_with(".js") {
            assert!(text.starts_with("// "), "{name}");
            assert!(text.contains("export "), "{name} is no ES module");
            for banned in [
                "innerHTML",
                "outerHTML",
                "eval(",
                "new Function",
                "document.write",
            ] {
                assert!(!text.contains(banned), "{name}: {banned}");
            }
        }
    }
}

// --- Page rules, fix round 1 ---

fn has(found: &[String], needle: &str) -> bool {
    found.iter().any(|p| p.contains(needle))
}

#[test]
fn every_way_to_end_a_comment_ends_it() {
    for page in [
        "<!--><script>x</script>",
        "<!---><script>x</script>",
        "<!-- a --!><script>x</script>",
        "<!-- a --><script>x</script>",
    ] {
        let found = problems(&[("index.html", page)]);
        assert!(has(&found, "inline script"), "{page}: {found:?}");
    }
    assert_eq!(
        check(&[("index.html", "<!-- <script>x</script> -->")], 99),
        Ok(())
    );
}

#[test]
fn javascript_urls_hidden_by_entities_or_white_space_are_reported() {
    for page in [
        "<a href=\"java&#x09;script:go()\">x</a>",
        "<a href=\"jav&#97;script:go()\">x</a>",
        "<a href=\"jav&#97script:go()\">x</a>",
        "<a href=\"javascript&colon;go()\">x</a>",
        "<a href=\"java\tscript:go()\">x</a>",
        "<a href=\"java\r\nscript:go()\">x</a>",
        "<a href=\"&#106;&#x61;vascript&#58;go()\">x</a>",
    ] {
        let found = problems(&[("index.html", page)]);
        assert!(has(&found, "javascript:"), "{page:?}: {found:?}");
    }
}

#[test]
fn a_literal_javascript_url_is_reported_once_per_file() {
    let found = problems(&[(
        "index.html",
        "<a href=\"javascript:a\">x</a><a href=\"javascript:b\">",
    )]);
    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn network_urls_hidden_by_entities_are_reported() {
    for page in [
        "<script src=\"&sol;&sol;cdn.example/x.js\"></script>",
        "<script src=\"&#47;/cdn.example/x.js\"></script>",
        "<link rel=stylesheet href=\"https&colon;//cdn.example/x.css\">",
        "<script src=\"ht\ttps://cdn.example/x.js\"></script>",
    ] {
        let found = problems(&[("index.html", page)]);
        assert!(has(&found, "network"), "{page:?}: {found:?}");
    }
}

#[test]
fn base_frames_objects_refresh_and_odd_script_sources_are_reported() {
    let cases = [
        ("<base href=\"assets/\">", "<base>"),
        ("<BASE>", "<base>"),
        ("<iframe src=\"https://evil.example/\"></iframe>", "network"),
        ("<frame src=//evil.example/>", "network"),
        (
            "<object data=\"http://evil.example/x.swf\"></object>",
            "network",
        ),
        ("<embed src=\"https://evil.example/x\">", "network"),
        (
            "<meta http-equiv=\"Refresh\" content=\"0; url=x\">",
            "refresh",
        ),
        ("<meta http-equiv=refresh content=0>", "refresh"),
        (
            "<script src=\"data:text/javascript,go()\"></script>",
            "data:",
        ),
        (
            "<script src=\" blob:http://127.0.0.1/x\"></script>",
            "blob:",
        ),
    ];
    for (page, needle) in cases {
        let found = problems(&[("index.html", page)]);
        assert!(has(&found, needle), "{page}: {found:?}");
    }
    let fine = "<iframe src=\"help.html\"></iframe><object data=\"a.svg\"></object>\
                <meta http-equiv=\"content-type\" content=\"text/html\"><script src=\"a.js\"></script>";
    assert_eq!(check(&[("index.html", fine)], usize::MAX), Ok(()));
}

#[test]
fn a_multibyte_character_in_a_tag_does_not_end_the_scan() {
    for page in [
        "<a =\"x\"\u{e4} onclick=\"go()\">x</a>",
        "<a ='\u{1f600}' onclick=go()>",
        "<a title=\"\u{e4}\" =\u{e4} onclick=go()>",
    ] {
        let found = problems(&[("index.html", page)]);
        assert!(has(&found, "inline handler"), "{page}: {found:?}");
    }
    let found = problems(&[("index.html", "<p =\"\u{e4}\">x</p><script>y</script>")]);
    assert!(has(&found, "inline script"), "{found:?}");
}

/// An address of this machine other than 127.0.0.1, if it has a network. Sends nothing.
fn network_address() -> Option<Ipv4Addr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

#[test]
fn only_loopback_is_also_called_localhost() {
    let hosts = |ip: [u8; 4]| allowed_hosts(SocketAddrV4::new(ip.into(), 8770));
    assert_eq!(hosts([127, 0, 0, 1]), ["127.0.0.1:8770", "localhost:8770"]);
    assert_eq!(hosts([192, 168, 1, 5]), ["192.168.1.5:8770"]);
}

#[tokio::test]
async fn the_default_listens_on_loopback_only() {
    let server = start(false).await;
    assert_eq!(*server.address.ip(), Ipv4Addr::LOCALHOST);
    assert_eq!(server.address.port(), port_of(&server));
    if let Some(ip) = network_address() {
        // A firewall may drop the packets without an answer: no connection within a second is as good as a refusal.
        let connect = TcpStream::connect((ip, server.address.port()));
        let reached = tokio::time::timeout(Duration::from_secs(1), connect).await;
        assert!(!matches!(reached, Ok(Ok(_))), "reached over {ip}");
    }
}

#[tokio::test]
async fn a_network_address_answers_to_its_own_name_only() {
    let Some(ip) = network_address() else { return };
    let server = start_with(ServeOptions {
        address: ip,
        ..ServeOptions::new(CSP)
    })
    .await;
    let port = server.address.port();
    assert_eq!(server.url, format!("http://{ip}:{port}/{}/", server.token));
    let path = format!("/{}/ping", server.token);
    for (host, origin, status) in [
        (format!("{ip}:{port}"), None, 200),
        (
            format!("{ip}:{port}"),
            Some(format!("http://{ip}:{port}")),
            200,
        ),
        (
            format!("{ip}:{port}"),
            Some(format!("http://127.0.0.1:{port}")),
            403,
        ),
        (format!("localhost:{port}"), None, 403),
        (format!("127.0.0.1:{port}"), None, 403),
        ("evil.example".to_string(), None, 403),
    ] {
        let mut headers = vec![("Host", host.as_str())];
        if let Some(origin) = &origin {
            headers.push(("Origin", origin));
        }
        let reply = request_at(ip, port, "GET", &path, &headers, "").await;
        assert_eq!(reply.status, status, "{host} {origin:?}");
    }
}

#[tokio::test]
async fn the_unspecified_address_is_refused() {
    let error = serve(
        routes,
        ServeOptions {
            address: Ipv4Addr::UNSPECIFIED,
            ..ServeOptions::new(CSP)
        },
    )
    .await
    .expect_err("0.0.0.0");
    assert!(error.to_string().contains("0.0.0.0:0"), "{error}");
}

const HALF_REQUEST: &[u8] = b"GET / HTTP/1.1\r\nHost: ";

async fn start_limited(max_connections: usize, header_timeout: Duration) -> LocalServer {
    let limits = Limits {
        max_connections,
        header_timeout,
    };
    serve_limited(routes, ServeOptions::new(CSP), limits)
        .await
        .expect("serve")
}

async fn connect(server: &LocalServer) -> TcpStream {
    TcpStream::connect(server.address).await.expect("connect")
}

/// Reads until the server closes the connection; `false` if it stays open for `within`.
async fn closed_within(stream: &mut TcpStream, within: Duration) -> bool {
    let mut rest = Vec::new();
    tokio::time::timeout(within, stream.read_to_end(&mut rest))
        .await
        .is_ok()
}

#[tokio::test]
async fn half_a_request_head_is_closed_after_the_timeout() {
    let server = start_limited(4, Duration::from_millis(200)).await;
    let mut stream = connect(&server).await;
    stream.write_all(HALF_REQUEST).await.expect("write");
    assert!(closed_within(&mut stream, Duration::from_secs(5)).await);
}

#[tokio::test]
async fn a_connection_above_the_limit_waits_for_a_free_one() {
    let server = start_limited(1, Duration::from_secs(60)).await;
    let mut held = connect(&server).await;
    held.write_all(HALF_REQUEST).await.expect("write");
    let host = host(server.address.port());
    let path = format!("/{}/ping", server.token);
    let ping = get_ping(&server, &host);
    tokio::pin!(ping);
    assert!(
        tokio::time::timeout(Duration::from_millis(300), &mut ping)
            .await
            .is_err(),
        "{path} was answered above the limit"
    );
    drop(held);
    let reply = tokio::time::timeout(Duration::from_secs(5), ping)
        .await
        .expect("served once the other connection is gone");
    assert_eq!(reply.status, 200);
}

#[tokio::test]
async fn shutdown_does_not_wait_for_a_connection_above_the_limit() {
    let server = start_limited(1, Duration::from_millis(300)).await;
    let mut held = connect(&server).await;
    held.write_all(HALF_REQUEST).await.expect("write");
    let _waiting = connect(&server).await;
    server.shutdown().notify_one();
    tokio::time::timeout(Duration::from_secs(5), server.finished())
        .await
        .expect("stopped")
        .expect("no error");
}

#[tokio::test]
async fn finished_waits_for_the_shutdown() {
    let server = start(false).await;
    assert!(
        tokio::time::timeout(Duration::from_millis(200), server.finished())
            .await
            .is_err()
    );
}
