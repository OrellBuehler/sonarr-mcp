mod common;
use common::*;
use serde_json::json;
use sonarr_mcp::sonarr::client::SonarrClient;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn setup() -> (MockServer, SonarrClient) {
    let server = MockServer::start().await;
    let client = SonarrClient::new(&server.uri(), "secret-key");
    (server, client)
}

#[tokio::test]
async fn sends_the_api_key_header_against_the_trimmed_base_url() {
    let server = MockServer::start().await;
    script(&server, vec![ok(json!({"ok": 1}))]).await;
    let client = SonarrClient::new(&format!("{}//", server.uri()), "secret-key");
    client.get("/api/v3/series").await.unwrap();
    let req = &server.received_requests().await.unwrap()[0];
    assert_eq!(req.url.path(), "/api/v3/series");
    assert_eq!(req.headers.get("x-api-key").unwrap(), "secret-key");
    assert_eq!(req.headers.get("accept").unwrap(), "application/json");
    assert!(req.headers.get("content-type").is_none());
}

#[tokio::test]
async fn refuses_to_follow_redirects_so_the_api_key_is_never_forwarded() {
    let (server, client) = setup().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(302).insert_header("location", "http://127.0.0.1:1/x"))
        .mount(&server)
        .await;
    let e = client.get("/api/v3/series").await.unwrap_err();
    assert_eq!(e.to_string(), "TypeError: fetch failed");
    let e = client
        .post("/api/v3/tag", Some(&json!({"label": "x"})))
        .await
        .unwrap_err();
    assert_eq!(e.to_string(), "TypeError: fetch failed");
    assert_eq!(
        client
            .fetch_text("/api/v3/log/file/a.txt")
            .await
            .unwrap_err()
            .to_string(),
        "TypeError: fetch failed"
    );
    assert_eq!(server.received_requests().await.unwrap().len(), 3);
}

#[tokio::test]
async fn sets_content_type_only_when_there_is_a_json_body() {
    let (server, client) = setup().await;
    script(&server, vec![ok(json!({"id": 1}))]).await;
    client
        .post("/api/v3/tag", Some(&json!({"label": "anime"})))
        .await
        .unwrap();
    let req = &server.received_requests().await.unwrap()[0];
    assert_eq!(req.method.to_string(), "POST");
    assert_eq!(req.headers.get("content-type").unwrap(), "application/json");
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&req.body).unwrap(),
        json!({"label": "anime"})
    );
}

#[tokio::test]
async fn throws_with_the_status_and_response_body_on_a_non_2xx_response() {
    let (server, client) = setup().await;
    script(&server, vec![error(400, r#"{"message":"nope"}"#)]).await;
    let e = client.get("/api/v3/series").await.unwrap_err();
    assert_eq!(
        e.to_string(),
        r#"Error: 400 Bad Request: {"message":"nope"}"#
    );
}

#[tokio::test]
async fn redacts_api_keys_from_error_bodies() {
    let (server, client) = setup().await;
    script(
        &server,
        vec![error(
            400,
            r#"[{"errorMessage":"failed: [GET] at [http://prowlarr:9696/4/api?t=tvsearch&apikey=88ef17&offset=0]. echo secret-key"}]"#,
        )],
    )
    .await;
    let text = client
        .get("/api/v3/indexer/test")
        .await
        .unwrap_err()
        .to_string();
    assert!(!text.contains("88ef17"));
    assert!(!text.contains("secret-key"));
    assert!(text.contains(r"&apikey=[redacted]&offset=0"));
}

#[tokio::test]
async fn returns_success_for_204_and_for_an_empty_json_body() {
    let (server, client) = setup().await;
    script(
        &server,
        vec![
            Reply {
                status: 204,
                body: String::new(),
                content_type: None,
            },
            Reply {
                status: 200,
                body: String::new(),
                content_type: Some("application/json"),
            },
        ],
    )
    .await;
    assert_eq!(
        client.delete("/api/v3/tag/1", None).await.unwrap(),
        json!({"success": true})
    );
    assert_eq!(
        client.post("/api/v3/queue/grab/1", None).await.unwrap(),
        json!({"success": true})
    );
}

#[tokio::test]
async fn returns_raw_text_for_non_json_responses() {
    let (server, client) = setup().await;
    script(&server, vec![text("log line"), text("log line")]).await;
    assert_eq!(
        client
            .fetch_text("/api/v3/log/file/sonarr.txt")
            .await
            .unwrap(),
        "log line"
    );
    assert_eq!(client.get("/x").await.unwrap(), json!("log line"));
}

#[tokio::test]
async fn reports_json_syntax_errors_like_node() {
    let (server, client) = setup().await;
    script(
        &server,
        vec![Reply {
            status: 200,
            body: "{not json".into(),
            content_type: Some("application/json"),
        }],
    )
    .await;
    assert_eq!(
        client.get("/x").await.unwrap_err().to_string(),
        "SyntaxError: Expected property name or '}' in JSON at position 1 (line 1 column 2)"
    );
}

#[tokio::test]
async fn wraps_a_request_timeout_in_a_readable_error() {
    let (server, client) = setup().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_delay(std::time::Duration::from_millis(500)))
        .mount(&server)
        .await;
    let client = client.with_timeout_ms(5);
    assert_eq!(
        client.get("/api/v3/series").await.unwrap_err().to_string(),
        "Error: Sonarr request timed out after 5ms"
    );
}

#[tokio::test]
async fn reports_connection_failures_as_fetch_failed() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let client = SonarrClient::new(&format!("http://127.0.0.1:{port}"), "k");
    assert_eq!(
        client.get("/x").await.unwrap_err().to_string(),
        "TypeError: fetch failed"
    );
}
