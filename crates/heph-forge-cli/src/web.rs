//! Embedded HTTP server for `heph-forge serve`: a JSON API plus a
//! zero-build Three.js preview page.
//!
//! | Route | Method | Purpose |
//! |---|---|---|
//! | `/` | GET | Interactive preview page (Three.js + GLTFLoader from a CDN) |
//! | `/api/health` | GET | `{ "ok": true, "version": ... }` |
//! | `/api/presets` | GET | Same JSON as the `forge.presets` tool |
//! | `/api/build` | POST | Build summary JSON (same as `forge.build`, without `out`) |
//! | `/api/glb` | GET/POST | Raw `model/gltf-binary` bytes (`?preset=&lod=` or JSON body) |
//!
//! POST bodies must be `Content-Type: application/json` (blocks no-preflight
//! cross-site form posts). When bound to a loopback address, requests whose
//! `Host` header is not `localhost`/`127.0.0.1`/`[::1]` are rejected with 403
//! (DNS-rebinding protection). Concurrent builds are capped by a semaphore.

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use heph_forge_mcp::ops::{self, BuildOutput, OpError};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::future::IntoFuture;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Notify, Semaphore};

/// The preview page served at `/`.
pub const INDEX_HTML: &str = include_str!("index.html");

/// Largest accepted request body (8 MiB).
pub const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;

/// Seconds to wait for open connections after Ctrl+C before exiting anyway.
pub const SHUTDOWN_GRACE_SECS: u64 = 3;

/// Router options.
#[derive(Clone, Copy, Debug)]
pub struct ServeOptions {
    /// Accept any `Host` header (needed when exposed on a non-loopback address).
    pub allow_any_host: bool,
    /// Maximum number of builds running at once.
    pub max_concurrent_builds: usize,
}

impl Default for ServeOptions {
    fn default() -> Self {
        Self {
            allow_any_host: false,
            max_concurrent_builds: std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4),
        }
    }
}

#[derive(Clone)]
struct AppState {
    allow_any_host: bool,
    builds: Arc<Semaphore>,
}

/// Builds the loopback-only router with default options.
pub fn router() -> Router {
    router_with(ServeOptions::default())
}

/// Builds the router with explicit options.
pub fn router_with(options: ServeOptions) -> Router {
    let state = AppState {
        allow_any_host: options.allow_any_host,
        builds: Arc::new(Semaphore::new(options.max_concurrent_builds.max(1))),
    };
    Router::new()
        .route("/", get(index))
        .route("/api/health", get(health))
        .route("/api/presets", get(presets))
        .route("/api/build", axum::routing::post(build))
        .route("/api/glb", get(glb_get).post(glb_post))
        .layer(axum::extract::DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware::from_fn_with_state(state.clone(), host_guard))
        .with_state(state)
}

/// Returns whether a `Host` header names the local machine.
pub fn is_loopback_host(host: &str) -> bool {
    let host = host.trim();
    let name = if host.starts_with('[') {
        match host.find(']') {
            Some(end) => &host[..=end],
            None => return false,
        }
    } else {
        host.split(':').next().unwrap_or_default()
    };
    name.eq_ignore_ascii_case("localhost") || name == "127.0.0.1" || name == "[::1]"
}

async fn host_guard(State(state): State<AppState>, req: Request, next: Next) -> Response {
    if !state.allow_any_host
        && let Some(host) = req.headers().get(header::HOST)
        && !host.to_str().is_ok_and(is_loopback_host)
    {
        return error_response(
            StatusCode::FORBIDDEN,
            "Host header is not a loopback name; start with --host 0.0.0.0 to serve other hosts",
        );
    }
    next.run(req).await
}

/// Binds `addr` and serves until Ctrl+C.
pub async fn serve(addr: SocketAddr) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let local = listener.local_addr()?;
    eprintln!("Heph Forge preview server listening on http://{local}/  (Ctrl+C to stop)");
    let options = ServeOptions {
        allow_any_host: !addr.ip().is_loopback(),
        ..ServeOptions::default()
    };
    let stop = Arc::new(Notify::new());
    let signal = stop.clone();
    let server = axum::serve(listener, router_with(options))
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            signal.notify_one();
        })
        .into_future();
    tokio::select! {
        result = server => result,
        () = async {
            stop.notified().await;
            tokio::time::sleep(Duration::from_secs(SHUTDOWN_GRACE_SECS)).await;
        } => {
            eprintln!("connections still open after {SHUTDOWN_GRACE_SECS}s; exiting");
            Ok(())
        }
    }
}

async fn index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

async fn health() -> Response {
    json_response(
        StatusCode::OK,
        &json!({ "ok": true, "name": "heph-forge", "version": env!("CARGO_PKG_VERSION") }),
    )
}

async fn presets() -> Response {
    match ops::presets(None, true) {
        Ok(v) => json_response(StatusCode::OK, &v),
        Err(e) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &e.0),
    }
}

/// A small error (status + message) turned into a JSON response at the edge.
type HttpError = (StatusCode, String);

fn parse_body(headers: &HeaderMap, body: &Bytes) -> Result<Value, HttpError> {
    let is_json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json"));
    if !is_json {
        return Err((
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "request body must be sent with `Content-Type: application/json`".to_string(),
        ));
    }
    let value: Value = serde_json::from_slice(body).map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            format!("request body must be JSON: {e}"),
        )
    })?;
    if !value.is_object() {
        return Err((
            StatusCode::BAD_REQUEST,
            "request body must be a JSON object".to_string(),
        ));
    }
    if value.get("out").is_some_and(|v| !v.is_null()) {
        return Err((
            StatusCode::BAD_REQUEST,
            "`out` is not supported over HTTP; download the bytes from /api/glb instead"
                .to_string(),
        ));
    }
    Ok(value)
}

/// Runs a CPU-bound build on the blocking pool.
async fn run_build(state: &AppState, args: Value) -> Result<BuildOutput, HttpError> {
    let permit = state.builds.clone().acquire_owned().await.map_err(|e| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            format!("build queue closed: {e}"),
        )
    })?;
    let joined = tokio::task::spawn_blocking(move || -> Result<BuildOutput, OpError> {
        let _permit = permit;
        let params = ops::parse_build_params(&args)?;
        ops::build_params(&params)
    })
    .await;
    match joined {
        Ok(Ok(out)) => Ok(out),
        Ok(Err(e)) => Err((StatusCode::BAD_REQUEST, e.0)),
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("build task failed: {e}"),
        )),
    }
}

async fn build(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    let args = match parse_body(&headers, &body) {
        Ok(v) => v,
        Err((status, msg)) => return error_response(status, &msg),
    };
    match run_build(&state, args).await {
        Ok(out) => json_response(StatusCode::OK, &out.summary),
        Err((status, msg)) => error_response(status, &msg),
    }
}

fn glb_response(out: BuildOutput) -> Response {
    let mut resp = (StatusCode::OK, out.glb).into_response();
    let headers = resp.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("model/gltf-binary"),
    );
    let name = out.summary["name"].as_str().unwrap_or("model");
    let safe: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let lod = out.summary["lod"].as_u64().unwrap_or(0);
    if let Ok(v) = HeaderValue::from_str(&format!(
        "attachment; filename=\"{}_lod{lod}.glb\"",
        if safe.is_empty() { "model" } else { &safe }
    )) {
        headers.insert(header::CONTENT_DISPOSITION, v);
    }
    for (key, value) in [
        ("x-forge-content-hash", &out.content_hash),
        ("x-forge-glb-hash", &out.glb_hash),
    ] {
        if let Ok(v) = HeaderValue::from_str(value) {
            headers.insert(key, v);
        }
    }
    resp
}

async fn glb_get(
    State(state): State<AppState>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let mut args = Map::new();
    for (key, value) in query {
        match key.as_str() {
            "preset" => {
                args.insert(key, json!(value));
            }
            "lod" => match value.parse::<u64>() {
                Ok(l) => {
                    args.insert(key, json!(l));
                }
                Err(_) => {
                    return error_response(
                        StatusCode::BAD_REQUEST,
                        "`lod` must be an integer in 0..=2",
                    );
                }
            },
            _ => {
                return error_response(
                    StatusCode::BAD_REQUEST,
                    &format!("unknown query parameter `{key}` (expected `preset`, `lod`)"),
                );
            }
        }
    }
    match run_build(&state, Value::Object(args)).await {
        Ok(out) => glb_response(out),
        Err((status, msg)) => error_response(status, &msg),
    }
}

async fn glb_post(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    let mut args = match parse_body(&headers, &body) {
        Ok(v) => v,
        Err((status, msg)) => return error_response(status, &msg),
    };
    if let Some(map) = args.as_object_mut() {
        map.remove("includeGlbBase64");
    }
    match run_build(&state, args).await {
        Ok(out) => glb_response(out),
        Err((status, msg)) => error_response(status, &msg),
    }
}

fn json_response(status: StatusCode, value: &Value) -> Response {
    let body = serde_json::to_vec(value).unwrap_or_default();
    (
        status,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        body,
    )
        .into_response()
}

fn error_response(status: StatusCode, message: &str) -> Response {
    json_response(status, &json!({ "error": message }))
}

#[cfg(test)]
mod tests {
    use super::is_loopback_host;

    #[test]
    fn loopback_host_names() {
        for ok in [
            "localhost",
            "LOCALHOST:47710",
            "127.0.0.1",
            "127.0.0.1:8080",
            "[::1]",
            "[::1]:47710",
        ] {
            assert!(is_loopback_host(ok), "{ok}");
        }
        for bad in [
            "evil.example",
            "evil.example:47710",
            "127.0.0.1.evil.example",
            "[::1",
            "localhost.evil",
            "",
        ] {
            assert!(!is_loopback_host(bad), "{bad}");
        }
    }
}
