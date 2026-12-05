mod common;
use common::*;
use serde_json::json;
use sonarr_mcp::tools::series::register;

fn series() -> serde_json::Value {
    json!([
        {
            "id": 1,
            "title": "Breaking Bad",
            "year": 2008,
            "monitored": true,
            "tvdbId": 81189,
            "qualityProfileId": 1,
            "overview": "long",
            "statistics": {"seasonCount": 5, "episodeFileCount": 62}
        },
        {"id": 2, "title": "The Wire", "year": 2002, "monitored": false, "tvdbId": 79126, "statistics": {}}
    ])
}

#[tokio::test]
async fn list_series_summarizes_and_filters_by_title_and_monitored_state() {
    let e = env(register).await;
    e.script(vec![ok(series()), ok(series())]).await;
    let res = e.call("list_series", json!({"search": "wire"})).await;
    assert_eq!(e.url(0).await, "/api/v3/series");
    let body = parsed(&res);
    assert_eq!(body["count"], 1);
    assert_eq!(body["series"][0]["id"], 2);
    assert_eq!(body["series"][0]["title"], "The Wire");
    assert!(body["series"][0].get("overview").is_none());

    let res = e.call("list_series", json!({"monitored": true})).await;
    assert_eq!(parsed(&res)["count"], 1);
}

#[tokio::test]
async fn list_series_passes_tvdb_id_through_and_can_return_full_objects() {
    let e = env(register).await;
    e.script(vec![ok(json!([series()[0].clone()]))]).await;
    let res = e
        .call("list_series", json!({"tvdb_id": 81189, "detailed": true}))
        .await;
    assert_eq!(e.url(0).await, "/api/v3/series?tvdbId=81189");
    assert_eq!(parsed(&res)["series"][0]["overview"], "long");
}

#[tokio::test]
async fn add_series_resolves_the_lookup_and_posts_the_merged_resource() {
    let e = env(register).await;
    e.script(vec![
        ok(json!([{"title": "Breaking Bad", "tvdbId": 81189, "seasons": []}])),
        ok(json!({"id": 9, "title": "Breaking Bad", "statistics": {}})),
    ])
    .await;
    let res = e
        .call(
            "add_series",
            json!({
                "tvdb_id": 81189,
                "quality_profile_id": 4,
                "root_folder_path": "/tv",
                "monitor": "future",
                "search_for_missing_episodes": true,
                "tags": [3]
            }),
        )
        .await;
    assert_eq!(e.url(0).await, "/api/v3/series/lookup?term=tvdb%3A81189");
    assert_eq!(e.method(1).await, "POST");
    assert_eq!(
        e.body(1).await.unwrap(),
        json!({
            "title": "Breaking Bad",
            "tvdbId": 81189,
            "seasons": [],
            "qualityProfileId": 4,
            "rootFolderPath": "/tv",
            "monitored": true,
            "seasonFolder": true,
            "tags": [3],
            "addOptions": {
                "monitor": "future",
                "searchForMissingEpisodes": true,
                "searchForCutoffUnmetEpisodes": false
            }
        })
    );
    assert_eq!(parsed(&res)["id"], 9);
}

#[tokio::test]
async fn add_series_prefers_the_exact_tvdb_match_and_falls_back_to_the_first_result() {
    let e = env(register).await;
    e.script(vec![
        ok(json!([{"title": "A", "tvdbId": 2}, {"title": "B", "tvdbId": 1}])),
        ok(json!({"id": 1})),
        ok(json!([{"title": "A", "tvdbId": 2}, {"title": "B", "tvdbId": 1}])),
        ok(json!({"id": 1})),
    ])
    .await;
    let args = |id: i64| json!({"tvdb_id": id, "quality_profile_id": 1, "root_folder_path": "/tv"});
    e.call("add_series", args(1)).await;
    e.call("add_series", args(99)).await;
    assert_eq!(e.body(1).await.unwrap()["title"], "B");
    assert_eq!(e.body(3).await.unwrap()["title"], "A");
}

#[tokio::test]
async fn add_series_errors_when_the_lookup_finds_nothing() {
    let e = env(register).await;
    e.script(vec![ok(json!([]))]).await;
    let res = e
        .call(
            "add_series",
            json!({"tvdb_id": 1, "quality_profile_id": 1, "root_folder_path": "/tv"}),
        )
        .await;
    assert!(res.is_error);
    assert_eq!(res.text, "Error: No series found on TVDB for tvdbId 1");
}

#[tokio::test]
async fn update_series_merges_onto_the_current_resource_and_only_changes_given_fields() {
    let e = env(register).await;
    e.script(vec![
        ok(json!({"id": 1, "title": "Breaking Bad", "monitored": true, "tags": [1]})),
        ok(json!({"id": 1, "title": "Breaking Bad", "statistics": {}})),
    ])
    .await;
    e.call(
        "update_series",
        json!({"id": 1, "monitored": false, "move_files": true}),
    )
    .await;
    assert_eq!(e.method(1).await, "PUT");
    assert_eq!(e.url(1).await, "/api/v3/series/1?moveFiles=true");
    assert_eq!(
        e.body(1).await.unwrap(),
        json!({"id": 1, "title": "Breaking Bad", "monitored": false, "tags": [1]})
    );
}

#[tokio::test]
async fn delete_series_passes_the_destructive_flags_explicitly() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("delete_series", json!({"id": 5, "delete_files": true}))
        .await;
    assert_eq!(e.url(0).await, "/api/v3/series/5?deleteFiles=true");
    assert_eq!(e.method(0).await, "DELETE");
}

#[tokio::test]
async fn edit_series_bulk_defaults_apply_tags_to_add_only_when_tags_are_given() {
    let e = env(register).await;
    e.script(vec![ok(json!([])), ok(json!([]))]).await;
    e.call(
        "edit_series_bulk",
        json!({"series_ids": [1, 2], "tags": [7]}),
    )
    .await;
    assert_eq!(
        e.body(0).await.unwrap(),
        json!({"seriesIds": [1, 2], "tags": [7], "applyTags": "add"})
    );
    e.call(
        "edit_series_bulk",
        json!({"series_ids": [1], "monitored": false}),
    )
    .await;
    assert_eq!(
        e.body(1).await.unwrap(),
        json!({"seriesIds": [1], "monitored": false})
    );
}

#[tokio::test]
async fn delete_series_bulk_sends_explicit_false_defaults_in_the_body() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("delete_series_bulk", json!({"series_ids": [1]}))
        .await;
    assert_eq!(e.method(0).await, "DELETE");
    assert_eq!(
        e.body(0).await.unwrap(),
        json!({"seriesIds": [1], "deleteFiles": false, "addImportListExclusion": false})
    );
}

#[tokio::test]
async fn set_season_monitored_only_touches_the_requested_seasons() {
    let e = env(register).await;
    e.script(vec![
        ok(json!({
            "id": 1,
            "title": "Show",
            "seasons": [
                {"seasonNumber": 0, "monitored": true},
                {"seasonNumber": 1, "monitored": true},
                {"seasonNumber": 2, "monitored": true}
            ]
        })),
        ok(json!({
            "id": 1,
            "title": "Show",
            "seasons": [
                {"seasonNumber": 0, "monitored": false},
                {"seasonNumber": 1, "monitored": true},
                {"seasonNumber": 2, "monitored": true}
            ]
        })),
    ])
    .await;
    let res = e
        .call(
            "set_season_monitored",
            json!({"series_id": 1, "monitored": false, "season_numbers": [0]}),
        )
        .await;
    assert_eq!(
        e.body(1).await.unwrap()["seasons"],
        json!([
            {"seasonNumber": 0, "monitored": false},
            {"seasonNumber": 1, "monitored": true},
            {"seasonNumber": 2, "monitored": true}
        ])
    );
    assert_eq!(parsed(&res)["seasons"][0]["monitored"], false);
}

#[tokio::test]
async fn set_season_monitored_applies_to_every_season_when_none_are_given() {
    let e = env(register).await;
    e.script(vec![
        ok(json!({"id": 1, "seasons": [{"seasonNumber": 1, "monitored": false}, {"seasonNumber": 2, "monitored": false}]})),
        ok(json!({"id": 1})),
    ])
    .await;
    e.call(
        "set_season_monitored",
        json!({"series_id": 1, "monitored": true}),
    )
    .await;
    assert_eq!(
        e.body(1).await.unwrap()["seasons"],
        json!([{"seasonNumber": 1, "monitored": true}, {"seasonNumber": 2, "monitored": true}])
    );
}

#[tokio::test]
async fn lookup_series_reduces_candidates_to_the_fields_that_matter() {
    let e = env(register).await;
    e.script(vec![ok(json!([
        {"title": "A", "tvdbId": 1, "seasons": [{}, {}], "id": 0, "overview": "o", "images": []},
        {"title": "B", "tvdbId": 2, "id": 9}
    ]))])
    .await;
    let res = e.call("lookup_series", json!({"term": "a & b"})).await;
    assert_eq!(e.url(0).await, "/api/v3/series/lookup?term=a+%26+b");
    assert_eq!(
        parsed(&res),
        json!({"count": 2, "results": [
            {"title": "A", "tvdbId": 1, "overview": "o", "seasonCount": 2},
            {"title": "B", "tvdbId": 2, "alreadyAdded": 9}
        ]})
    );
}

#[tokio::test]
async fn surfaces_api_errors_as_tool_errors() {
    let e = env(register).await;
    e.script(vec![error(404, "not found")]).await;
    let res = e.call("get_series", json!({"id": 99})).await;
    assert!(res.is_error);
    assert!(res.text.contains("404"));
}

#[tokio::test]
async fn get_series_forwards_the_season_images_flag() {
    let e = env(register).await;
    e.script(vec![ok(json!({"id": 5}))]).await;
    e.call(
        "get_series",
        json!({"id": 5, "include_season_images": false}),
    )
    .await;
    assert_eq!(e.url(0).await, "/api/v3/series/5?includeSeasonImages=false");
}

#[tokio::test]
async fn tools_that_filter_or_map_report_non_array_upstream_data_like_javascript() {
    let e = env(register).await;
    e.script(vec![
        ok(json!({"a": 1})),
        ok(json!(null)),
        ok(json!([null])),
    ])
    .await;
    let res = e.call("list_series", json!({"search": "x"})).await;
    assert_eq!(res.text, "TypeError: rows.filter is not a function");
    let res = e.call("list_series", json!({})).await;
    assert_eq!(
        res.text,
        "TypeError: Cannot read properties of null (reading 'length')"
    );
    let res = e.call("list_series", json!({})).await;
    assert_eq!(
        res.text,
        "TypeError: Cannot read properties of null (reading 'statistics')"
    );
}
