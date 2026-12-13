mod common;
use common::*;
use serde_json::json;
use sonarr_mcp::registry::Registry;
use sonarr_mcp::tools::{blocklist, calendar, history, organization, profiles, wanted};

fn register(r: &mut Registry) {
    calendar::register(r);
    wanted::register(r);
    history::register(r);
    blocklist::register(r);
    organization::register(r);
    profiles::register(r);
}

#[tokio::test]
async fn get_calendar_includes_the_series_by_default_and_comma_joins_tags() {
    let e = env(register).await;
    e.script(vec![ok(
        json!([{"id": 1, "seasonNumber": 1, "episodeNumber": 1, "series": {"title": "Show"}}]),
    )])
    .await;
    let res = e
        .call(
            "get_calendar",
            json!({"start": "2026-09-01", "end": "2026-09-08", "tags": [1, 2]}),
        )
        .await;
    assert_eq!(
        e.url(0).await,
        "/api/v3/calendar?start=2026-09-01&end=2026-09-08&includeSeries=true&tags=1%2C2"
    );
    assert_eq!(parsed(&res)["episodes"][0]["seriesTitle"], "Show");
}

#[tokio::test]
async fn get_missing_episodes_summarizes_the_paged_records() {
    let e = env(register).await;
    e.script(vec![ok(json!({
        "page": 1,
        "totalRecords": 2,
        "records": [
            {"id": 1, "seasonNumber": 1, "episodeNumber": 1, "overview": "long"},
            {"id": 2, "seasonNumber": 1, "episodeNumber": 2, "overview": "long"}
        ]
    }))])
    .await;
    let res = e
        .call("get_missing_episodes", json!({"page": 1, "page_size": 20}))
        .await;
    assert_eq!(
        e.url(0).await,
        "/api/v3/wanted/missing?page=1&pageSize=20&includeSeries=true"
    );
    let body = parsed(&res);
    assert_eq!(body["totalRecords"], 2);
    assert!(body["records"][0].get("overview").is_none());
}

#[tokio::test]
async fn get_history_sends_event_types_as_numeric_ids_and_repeats_series_ids() {
    let e = env(register).await;
    e.script(vec![ok(json!({"records": []}))]).await;
    e.call(
        "get_history",
        json!({"event_type": ["grabbed", "downloadFailed"], "series_ids": [1, 2]}),
    )
    .await;
    assert_eq!(
        e.url(0).await,
        "/api/v3/history?eventType=1&eventType=4&seriesIds=1&seriesIds=2"
    );
}

#[tokio::test]
async fn mark_history_item_failed_posts_to_the_failed_endpoint() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("mark_history_item_failed", json!({"id": 42})).await;
    assert_eq!(e.method(0).await, "POST");
    assert_eq!(e.url(0).await, "/api/v3/history/failed/42");
}

#[tokio::test]
async fn remove_blocklist_items_sends_the_ids_in_the_body() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("remove_blocklist_items", json!({"ids": [3, 4]}))
        .await;
    assert_eq!(e.method(0).await, "DELETE");
    assert_eq!(e.body(0).await.unwrap(), json!({"ids": [3, 4]}));
}

#[tokio::test]
async fn list_root_folders_reports_the_unmapped_folder_count_instead_of_the_list() {
    let e = env(register).await;
    e.script(vec![ok(
        json!([{"id": 1, "path": "/tv", "accessible": true, "unmappedFolders": [{}, {}]}]),
    )])
    .await;
    let res = e.call("list_root_folders", json!({})).await;
    assert_eq!(
        parsed(&res)["rootFolders"][0],
        json!({"id": 1, "path": "/tv", "accessible": true, "unmappedFolderCount": 2})
    );
}

#[tokio::test]
async fn list_import_list_exclusions_uses_the_paged_endpoint_with_a_default_page_size() {
    let e = env(register).await;
    e.script(vec![
        ok(json!({"page": 1, "pageSize": 100, "totalRecords": 1, "records": [{"id": 1}]})),
        ok(json!({"records": []})),
    ])
    .await;
    let res = e.call("list_import_list_exclusions", json!({})).await;
    assert_eq!(
        e.url(0).await,
        "/api/v3/importlistexclusion/paged?pageSize=100"
    );
    assert_eq!(parsed(&res)["totalRecords"], 1);
    assert_eq!(parsed(&res)["records"][0], json!({"id": 1}));
    e.call(
        "list_import_list_exclusions",
        json!({"page": 2, "page_size": 5, "sort_key": "title", "sort_direction": "ascending"}),
    )
    .await;
    assert_eq!(
        e.url(1).await,
        "/api/v3/importlistexclusion/paged?page=2&pageSize=5&sortKey=title&sortDirection=ascending"
    );
}

#[tokio::test]
async fn list_quality_profiles_reduces_items_to_the_allowed_quality_names() {
    let e = env(register).await;
    e.script(vec![ok(json!([{
        "id": 1,
        "name": "HD",
        "cutoff": 9,
        "items": [
            {"allowed": true, "quality": {"name": "WEBDL-1080p"}},
            {"allowed": false, "quality": {"name": "SDTV"}},
            {"allowed": true, "name": "HD Group"}
        ]
    }]))])
    .await;
    let body = parsed(&e.call("list_quality_profiles", json!({})).await);
    assert_eq!(
        body["profiles"][0]["allowedQualities"],
        json!(["WEBDL-1080p", "HD Group"])
    );
}

#[tokio::test]
async fn create_tag_posts_the_label() {
    let e = env(register).await;
    e.script(vec![ok(json!({"id": 3, "label": "anime"}))]).await;
    e.call("create_tag", json!({"label": "anime"})).await;
    assert_eq!(e.body(0).await.unwrap(), json!({"label": "anime"}));
}
