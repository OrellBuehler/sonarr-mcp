mod common;
use common::*;
use serde_json::json;
use sonarr_mcp::tools::system::register;

#[tokio::test]
async fn get_health_wraps_the_issue_list_with_a_count() {
    let e = env(register).await;
    e.script(vec![ok(
        json!([{"source": "IndexerStatusCheck", "type": "warning"}]),
    )])
    .await;
    let body = parsed(&e.call("get_health", json!({})).await);
    assert_eq!(e.url(0).await, "/api/v3/health");
    assert_eq!(body["count"], 1);
}

#[tokio::test]
async fn list_logs_defaults_to_newest_first() {
    let e = env(register).await;
    e.script(vec![ok(json!({"records": []}))]).await;
    e.call("list_logs", json!({"level": "error"})).await;
    assert_eq!(
        e.url(0).await,
        "/api/v3/log?sortKey=time&sortDirection=descending&level=error"
    );
}

#[tokio::test]
async fn get_log_file_returns_the_raw_text_unquoted() {
    let e = env(register).await;
    e.script(vec![text("2026-09-05 error boom")]).await;
    let res = e
        .call("get_log_file", json!({"filename": "sonarr.txt"}))
        .await;
    assert_eq!(e.url(0).await, "/api/v3/log/file/sonarr.txt");
    assert_eq!(res.text, "2026-09-05 error boom");
}

#[tokio::test]
async fn get_log_file_only_accepts_plain_file_names() {
    let e = env(register).await;
    e.script(vec![text("ok")]).await;
    let res = e
        .call("get_log_file", json!({"filename": "sonarr.debug.0.txt"}))
        .await;
    assert!(!res.is_error, "{}", res.text);
    for filename in [
        "..",
        ".",
        "../config.xml",
        "a/b.txt",
        "a\\b.txt",
        "%2e%2e",
        "",
    ] {
        let res = e.call("get_log_file", json!({"filename": filename})).await;
        assert!(res.is_error, "{filename}");
        assert!(
            res.text.starts_with("MCP error -32602"),
            "{filename}: {}",
            res.text
        );
    }
    assert_eq!(e.requests().await.len(), 1);
}

#[tokio::test]
async fn restart_sonarr_posts_to_the_restart_endpoint() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("restart_sonarr", json!({})).await;
    assert_eq!(e.method(0).await, "POST");
    assert_eq!(e.url(0).await, "/api/v3/system/restart");
}
