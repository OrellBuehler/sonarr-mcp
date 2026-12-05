mod common;
use common::*;
use serde_json::json;
use sonarr_mcp::tools::releases::register;

fn releases() -> serde_json::Value {
    json!([
        {
            "guid": "a",
            "title": "Show.S01E01.1080p",
            "indexerId": 2,
            "quality": {"quality": {"name": "WEBDL-1080p"}},
            "rejected": false
        },
        {"guid": "b", "title": "Show.S01E01.720p", "indexerId": 2, "rejected": true, "rejections": ["size"]}
    ])
}

#[tokio::test]
async fn search_releases_summarizes_and_can_drop_rejected_releases() {
    let e = env(register).await;
    e.script(vec![ok(releases())]).await;
    let res = e
        .call(
            "search_releases",
            json!({"episode_id": 4, "include_rejected": false}),
        )
        .await;
    assert_eq!(e.url(0).await, "/api/v3/release?episodeId=4");
    let body = parsed(&res);
    assert_eq!(body["count"], 1);
    assert_eq!(body["releases"][0]["guid"], "a");
    assert_eq!(body["releases"][0]["quality"], "WEBDL-1080p");
}

#[tokio::test]
async fn search_releases_keeps_rejected_releases_by_default() {
    let e = env(register).await;
    e.script(vec![ok(releases())]).await;
    let body = parsed(
        &e.call(
            "search_releases",
            json!({"series_id": 1, "season_number": 2}),
        )
        .await,
    );
    assert_eq!(e.url(0).await, "/api/v3/release?seriesId=1&seasonNumber=2");
    assert_eq!(body["count"], 2);
}

#[tokio::test]
async fn grab_release_posts_the_guid_and_indexer_id() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("grab_release", json!({"guid": "a", "indexer_id": 2}))
        .await;
    assert_eq!(
        e.body(0).await.unwrap(),
        json!({"guid": "a", "indexerId": 2})
    );
}

#[tokio::test]
async fn parse_release_title_forwards_the_title() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("parse_release_title", json!({"title": "Show.S01E01"}))
        .await;
    assert_eq!(e.url(0).await, "/api/v3/parse?title=Show.S01E01");
}

#[tokio::test]
async fn get_rename_preview_counts_the_affected_files() {
    let e = env(register).await;
    e.script(vec![ok(json!([{"episodeFileId": 1}]))]).await;
    let res = e.call("get_rename_preview", json!({"series_id": 3})).await;
    assert_eq!(e.url(0).await, "/api/v3/rename?seriesId=3");
    assert_eq!(parsed(&res)["count"], 1);
}
