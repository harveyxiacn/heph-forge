//! HTTP API tests for `heph-forge serve` (router-level and over a real socket).

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use heph_forge_cli::web::router;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn send(req: Request<Body>) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let resp = router().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let body = to_bytes(resp.into_body(), 64 * 1024 * 1024)
        .await
        .unwrap()
        .to_vec();
    (status, headers, body)
}

fn post_json(uri: &str, body: &Value) -> Request<Body> {
    Request::post(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

#[tokio::test]
async fn presets_endpoint_lists_recipes() {
    let (status, headers, body) =
        send(Request::get("/api/presets").body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        headers[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("application/json")
    );
    let v: Value = serde_json::from_slice(&body).unwrap();
    let presets = v["presets"].as_array().unwrap();
    assert_eq!(
        presets.len(),
        heph_forge::assets::BUILTIN_RECIPE_NAMES.len()
    );
    assert!(presets.iter().all(|p| p["recipe"]["root"].is_object()));
}

#[tokio::test]
async fn build_endpoint_returns_summary() {
    let (status, _, body) = send(post_json(
        "/api/build",
        &json!({"preset": "gate_arch", "lod": 1}),
    ))
    .await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let v: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["name"], "gate_arch");
    assert_eq!(v["lod"], 1);
    assert_eq!(v["contentHash"].as_str().unwrap().len(), 64);
    assert!(v.get("glbBase64").is_none());

    let recipe = json!({"name": "cube", "root": {"kind": "box", "size": [2, 1, 1]}});
    let (status, _, body) = send(post_json(
        "/api/build",
        &json!({"recipe": recipe, "includeGlbBase64": true}),
    ))
    .await;
    assert_eq!(status, StatusCode::OK);
    let v: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["stats"]["lodTriangles"][0], 12);
    assert!(v["glbBase64"].as_str().unwrap().starts_with("Z2xURg")); // "glTF"
}

#[tokio::test]
async fn build_endpoint_rejects_bad_requests() {
    for body in [
        json!({"recipe": {"name": "bad", "root": {"kind": "sphere", "radius": -1}}}),
        json!({"preset": "gate_arch", "lod": 7}),
        json!({"preset": "gate_arch", "out": "x.glb"}),
        json!({}),
        json!([1, 2]),
    ] {
        let (status, _, resp) = send(post_json("/api/build", &body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        let v: Value = serde_json::from_slice(&resp).unwrap();
        assert!(v["error"].as_str().is_some_and(|e| !e.is_empty()));
    }
    let (status, _, _) = send(
        Request::post("/api/build")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("not json"))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn post_requires_json_content_type() {
    for uri in ["/api/build", "/api/glb"] {
        let (status, _, _) = send(
            Request::post(uri)
                .header(header::CONTENT_TYPE, "text/plain")
                .body(Body::from(r#"{"preset":"gate_arch"}"#))
                .unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{uri}");
        let (status, _, _) = send(
            Request::post(uri)
                .body(Body::from(r#"{"preset":"gate_arch"}"#))
                .unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{uri}");
    }
    let (status, _, _) = send(
        Request::post("/api/build")
            .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
            .body(Body::from(r#"{"preset":"gate_arch"}"#))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn foreign_host_headers_are_rejected_on_loopback() {
    let (status, _, _) = send(
        Request::get("/api/presets")
            .header(header::HOST, "evil.example:47710")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = send(
        Request::get("/api/presets")
            .header(header::HOST, "localhost:47710")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let open = heph_forge_cli::web::router_with(heph_forge_cli::web::ServeOptions {
        allow_any_host: true,
        max_concurrent_builds: 1,
    });
    let resp = open
        .oneshot(
            Request::get("/api/health")
                .header(header::HOST, "forge.lan:47710")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn glb_endpoint_serves_binary() {
    let (status, headers, body) = send(
        Request::get("/api/glb?preset=kart_chassis&lod=2")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "model/gltf-binary");
    assert_eq!(&body[..4], b"glTF");
    let info = heph_forge::validate_glb(&body).unwrap();
    assert_eq!(info.json["asset"]["extras"]["lod"], 2);
    assert_eq!(
        headers["x-forge-glb-hash"].to_str().unwrap(),
        heph_forge::blake3_hex(&body)
    );

    let (status, headers, post_body) = send(post_json(
        "/api/glb",
        &json!({"preset": "kart_chassis", "lod": 2}),
    ))
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(post_body, body);
    assert!(
        headers[header::CONTENT_DISPOSITION]
            .to_str()
            .unwrap()
            .contains("kart_chassis_lod2.glb")
    );

    let (status, _, _) = send(
        Request::get("/api/glb?lod=x&preset=gate_arch")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _, _) = send(
        Request::get("/api/glb?colour=red")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn index_page_and_health() {
    let (status, headers, body) = send(Request::get("/").body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        headers[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/html")
    );
    let html = String::from_utf8(body).unwrap();
    assert!(html.contains("GLTFLoader"));
    assert!(html.contains("/api/build"));

    let (status, _, body) = send(Request::get("/api/health").body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    let v: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["ok"], true);
}

#[tokio::test]
async fn serves_over_a_real_socket() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, router()).await });

    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream
        .write_all(b"GET /api/presets HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.unwrap();
    let text = String::from_utf8_lossy(&raw);
    assert!(text.starts_with("HTTP/1.1 200"), "{text}");
    assert!(text.contains("spatial_pedestal"));
    server.abort();
}
