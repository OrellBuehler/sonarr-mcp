mod common;
use common::*;
use serde_json::json;
use sonarr_mcp::tools::episodes::register;

fn episodes() -> serde_json::Value {
    json!([
        {"id": 1, "seriesId": 5, "seasonNumber": 1, "episodeNumber": 1, "hasFile": true, "monitored": true},
        {"id": 2, "seriesId": 5, "seasonNumber": 1, "episodeNumber": 2, "hasFile": false, "monitored": true},
        {"id": 3, "seriesId": 5, "seasonNumber": 1, "episodeNumber": 3, "hasFile": false, "monitored": false}
    ])
}

#[tokio::test]
async fn list_episodes_builds_the_query_and_filters_locally() {
    let e = env(register).await;
    e.script(vec![ok(episodes())]).await;
    let res = e
        .call(
            "list_episodes",
            json!({"series_id": 5, "season_number": 1, "missing_only": true, "monitored": true}),
        )
        .await;
    assert_eq!(e.url(0).await, "/api/v3/episode?seriesId=5&seasonNumber=1");
    let body = parsed(&res);
    assert_eq!(body["count"], 1);
    assert_eq!(body["episodes"][0]["id"], 2);
}

#[tokio::test]
async fn list_episodes_repeats_episode_ids_as_separate_query_parameters() {
    let e = env(register).await;
    e.script(vec![ok(json!([]))]).await;
    e.call("list_episodes", json!({"episode_ids": [1, 2]}))
        .await;
    assert_eq!(e.url(0).await, "/api/v3/episode?episodeIds=1&episodeIds=2");
}

#[tokio::test]
async fn list_episodes_returns_full_objects_when_detailed() {
    let e = env(register).await;
    e.script(vec![ok(json!([{"id": 1, "overview": "long"}]))])
        .await;
    let res = e.call("list_episodes", json!({"detailed": true})).await;
    assert_eq!(parsed(&res)["episodes"][0]["overview"], "long");
}

#[tokio::test]
async fn set_episodes_monitored_puts_the_monitor_payload() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "set_episodes_monitored",
        json!({"episode_ids": [1, 2], "monitored": false}),
    )
    .await;
    assert_eq!(e.method(0).await, "PUT");
    assert_eq!(e.url(0).await, "/api/v3/episode/monitor");
    assert_eq!(
        e.body(0).await.unwrap(),
        json!({"episodeIds": [1, 2], "monitored": false})
    );
}

#[tokio::test]
async fn delete_episode_files_sends_the_id_list_in_the_body() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("delete_episode_files", json!({"episode_file_ids": [8, 9]}))
        .await;
    assert_eq!(e.method(0).await, "DELETE");
    assert_eq!(e.url(0).await, "/api/v3/episodefile/bulk");
    assert_eq!(e.body(0).await.unwrap(), json!({"episodeFileIds": [8, 9]}));
}

#[tokio::test]
async fn update_episode_files_omits_fields_that_were_not_given() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "update_episode_files",
        json!({"episode_file_ids": [1], "release_group": "GRP"}),
    )
    .await;
    assert_eq!(e.url(0).await, "/api/v3/episodefile/editor");
    assert_eq!(
        e.body(0).await.unwrap(),
        json!({"episodeFileIds": [1], "releaseGroup": "GRP"})
    );
}

#[tokio::test]
async fn list_episode_files_counts_the_returned_files() {
    let e = env(register).await;
    e.script(vec![ok(json!([{"id": 1}, {"id": 2}]))]).await;
    let res = e
        .call(
            "list_episode_files",
            json!({"series_id": 5, "episode_file_ids": [1, 2]}),
        )
        .await;
    assert_eq!(
        e.url(0).await,
        "/api/v3/episodefile?seriesId=5&episodeFileIds=1&episodeFileIds=2"
    );
    assert_eq!(parsed(&res)["count"], 2);
}

#[tokio::test]
async fn delete_episode_file_deletes_by_id() {
    let e = env(register).await;
    e.script(vec![Reply {
        status: 204,
        body: String::new(),
        content_type: None,
    }])
    .await;
    let res = e.call("delete_episode_file", json!({"id": 4})).await;
    assert_eq!(e.method(0).await, "DELETE");
    assert_eq!(e.url(0).await, "/api/v3/episodefile/4");
    assert_eq!(parsed(&res), json!({"success": true}));
}
