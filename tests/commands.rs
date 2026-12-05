mod common;
use common::*;
use serde_json::json;
use sonarr_mcp::tools::commands::{register, COMMANDS};

#[tokio::test]
async fn run_command_merges_extra_params_into_the_body() {
    let e = env(register).await;
    e.script(vec![ok(
        json!({"id": 3, "commandName": "RssSync", "status": "queued"}),
    )])
    .await;
    let res = e
        .call(
            "run_command",
            json!({"name": "RssSync", "params": {"seriesId": 4}}),
        )
        .await;
    assert_eq!(e.url(0).await, "/api/v3/command");
    assert_eq!(
        e.body(0).await.unwrap(),
        json!({"name": "RssSync", "seriesId": 4})
    );
    let body = parsed(&res);
    assert_eq!(body["id"], 3);
    assert_eq!(body["name"], "RssSync");
    assert_eq!(body["status"], "queued");
}

#[tokio::test]
async fn run_command_only_accepts_allowlisted_command_names() {
    let e = env(register).await;
    e.script(COMMANDS.iter().map(|_| ok(json!({"id": 1}))).collect())
        .await;
    for name in COMMANDS {
        let res = e.call("run_command", json!({"name": name})).await;
        assert!(!res.is_error, "{name}: {}", res.text);
    }
    for name in [
        "ApplicationUpdate",
        "ResetApiKey",
        "DeleteLogFiles",
        "DeleteUpdateLogFiles",
        "ClearLog",
        "CleanUpRecycleBin",
        "ResetQualityDefinitions",
        "rsssync",
        "",
    ] {
        let res = e.call("run_command", json!({"name": name})).await;
        assert!(res.is_error, "{name}");
        assert!(
            res.text.starts_with("MCP error -32602"),
            "{name}: {}",
            res.text
        );
        assert!(!COMMANDS.contains(&name));
    }
    let description = &e.registry.entry("run_command").unwrap().description;
    assert!(!description.contains("ApplicationUpdate,"));
}

#[tokio::test]
async fn run_command_does_not_let_params_override_the_command_name() {
    let e = env(register).await;
    e.script(vec![ok(json!({"id": 3}))]).await;
    e.call(
        "run_command",
        json!({
            "name": "RssSync",
            "params": {"name": "ApplicationUpdate", "Name": "ResetApiKey", "NAME": "x", "seriesId": 4}
        }),
    )
    .await;
    assert_eq!(
        e.body(0).await.unwrap(),
        json!({"name": "RssSync", "seriesId": 4})
    );
}

#[tokio::test]
async fn search_season_sends_season_search_with_the_season_number() {
    let e = env(register).await;
    e.script(vec![ok(json!({"id": 1}))]).await;
    e.call("search_season", json!({"series_id": 2, "season_number": 3}))
        .await;
    assert_eq!(
        e.body(0).await.unwrap(),
        json!({"name": "SeasonSearch", "seriesId": 2, "seasonNumber": 3})
    );
}

#[tokio::test]
async fn refresh_series_omits_series_id_when_refreshing_everything() {
    let e = env(register).await;
    e.script(vec![ok(json!({"id": 1}))]).await;
    e.call("refresh_series", json!({})).await;
    assert_eq!(e.body(0).await.unwrap(), json!({"name": "RefreshSeries"}));
}

#[tokio::test]
async fn search_episodes_sends_the_episode_id_list() {
    let e = env(register).await;
    e.script(vec![ok(json!({"id": 1}))]).await;
    e.call("search_episodes", json!({"episode_ids": [11, 12]}))
        .await;
    assert_eq!(
        e.body(0).await.unwrap(),
        json!({"name": "EpisodeSearch", "episodeIds": [11, 12]})
    );
}

#[tokio::test]
async fn list_commands_summarizes_and_prefers_command_name() {
    let e = env(register).await;
    e.script(vec![ok(
        json!([{"id": 1, "name": "RssSync", "commandName": "RSS Sync", "status": "completed"}]),
    )])
    .await;
    let body = parsed(&e.call("list_commands", json!({})).await);
    assert_eq!(body["count"], 1);
    assert_eq!(body["commands"][0]["name"], "RSS Sync");
}

#[tokio::test]
async fn cancel_command_deletes_the_command() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("cancel_command", json!({"id": 8})).await;
    assert_eq!(e.method(0).await, "DELETE");
    assert_eq!(e.url(0).await, "/api/v3/command/8");
}
