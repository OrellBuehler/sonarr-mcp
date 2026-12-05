mod common;
use common::*;
use serde_json::json;
use sonarr_mcp::tools::queue::register;

#[tokio::test]
async fn get_queue_forwards_paging_and_repeated_filters() {
    let e = env(register).await;
    e.script(vec![ok(json!({"page": 1, "records": []}))]).await;
    e.call(
        "get_queue",
        json!({"page": 2, "page_size": 50, "series_ids": [3, 4], "status": ["warning"], "protocol": "torrent"}),
    )
    .await;
    assert_eq!(
        e.url(0).await,
        "/api/v3/queue?page=2&pageSize=50&seriesIds=3&seriesIds=4&protocol=torrent&status=warning"
    );
}

#[tokio::test]
async fn remove_queue_item_defaults_remove_from_client_and_blocklist_to_false() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("remove_queue_item", json!({"id": 12})).await;
    assert_eq!(
        e.url(0).await,
        "/api/v3/queue/12?removeFromClient=false&blocklist=false&skipRedownload=false"
    );
}

#[tokio::test]
async fn remove_queue_items_sends_ids_in_the_body_and_flags_in_the_query() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "remove_queue_items",
        json!({"ids": [1, 2], "blocklist": true}),
    )
    .await;
    assert_eq!(
        e.url(0).await,
        "/api/v3/queue/bulk?removeFromClient=false&blocklist=true&skipRedownload=false"
    );
    assert_eq!(e.body(0).await.unwrap(), json!({"ids": [1, 2]}));
}

#[tokio::test]
async fn removes_from_the_download_client_only_when_asked() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "remove_queue_item",
        json!({"id": 12, "remove_from_client": true}),
    )
    .await;
    assert!(e.url(0).await.contains("removeFromClient=true"));
    let description = &e.registry.entry("remove_queue_item").unwrap().description;
    assert!(description.contains("unless remove_from_client is true"));
}

#[tokio::test]
async fn get_queue_details_counts_the_returned_items() {
    let e = env(register).await;
    e.script(vec![ok(json!([{"id": 1}, {"id": 2}]))]).await;
    let res = e.call("get_queue_details", json!({"series_id": 5})).await;
    assert_eq!(e.url(0).await, "/api/v3/queue/details?seriesId=5");
    assert_eq!(parsed(&res)["count"], 2);
}

#[tokio::test]
async fn grab_queue_item_posts_without_a_body() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("grab_queue_item", json!({"id": 7})).await;
    assert_eq!(e.method(0).await, "POST");
    assert_eq!(e.url(0).await, "/api/v3/queue/grab/7");
    assert!(e.body(0).await.is_none());
    let req = &e.requests().await[0];
    assert!(req.headers.get("content-type").is_none());
}

#[tokio::test]
async fn grab_queue_items_posts_the_ids() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("grab_queue_items", json!({"ids": [7, 8]})).await;
    assert_eq!(e.url(0).await, "/api/v3/queue/grab/bulk");
    assert_eq!(e.body(0).await.unwrap(), json!({"ids": [7, 8]}));
}
