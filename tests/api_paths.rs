mod common;
use common::*;
use serde_json::{json, Value};
use sonarr_mcp::server::build_registry;

async fn hits(tool: &str, args: Value, replies: Vec<Reply>) -> Vec<(String, String)> {
    let server = wiremock::MockServer::start().await;
    let e = Env {
        registry: build_registry(ctx_for(&server)),
        server,
    };
    e.script(replies).await;
    let res = e.call(tool, args).await;
    assert!(!res.is_error, "{tool}: {}", res.text);
    let mut out = Vec::new();
    for i in 0..e.requests().await.len() {
        out.push((e.method(i).await, e.url(i).await));
    }
    out
}

fn reply_for(tool: &str) -> Reply {
    let list = tool.starts_with("list_") && tool != "list_tag_details"
        || tool.ends_with("_schema") && !tool.contains("quality");
    ok(if list { json!([]) } else { json!({"id": 1}) })
}

#[tokio::test]
async fn tools_hit_their_endpoints() {
    let cases = [
        (
            "add_import_list_exclusion",
            json!({"tvdb_id": 1, "title": "x"}),
            "POST",
            "/api/v3/importlistexclusion",
        ),
        (
            "add_remote_path_mapping",
            json!({"host": "h", "remote_path": "/a", "local_path": "/b"}),
            "POST",
            "/api/v3/remotepathmapping",
        ),
        (
            "add_root_folder",
            json!({"path": "/tv"}),
            "POST",
            "/api/v3/rootfolder",
        ),
        (
            "create_custom_format",
            json!({"custom_format": {"name": "x"}}),
            "POST",
            "/api/v3/customformat",
        ),
        (
            "create_download_client",
            json!({"config": {"name": "x"}}),
            "POST",
            "/api/v3/downloadclient",
        ),
        (
            "create_import_list",
            json!({"config": {"name": "x"}}),
            "POST",
            "/api/v3/importlist",
        ),
        (
            "create_indexer",
            json!({"config": {"name": "x"}}),
            "POST",
            "/api/v3/indexer",
        ),
        (
            "create_quality_profile",
            json!({"profile": {"name": "x"}}),
            "POST",
            "/api/v3/qualityprofile",
        ),
        (
            "create_release_profile",
            json!({"release_profile": {"enabled": true}}),
            "POST",
            "/api/v3/releaseprofile",
        ),
        (
            "delete_custom_format",
            json!({"id": 3}),
            "DELETE",
            "/api/v3/customformat/3",
        ),
        (
            "delete_download_client",
            json!({"id": 3}),
            "DELETE",
            "/api/v3/downloadclient/3",
        ),
        (
            "delete_import_list",
            json!({"id": 3}),
            "DELETE",
            "/api/v3/importlist/3",
        ),
        (
            "delete_import_list_exclusion",
            json!({"id": 3}),
            "DELETE",
            "/api/v3/importlistexclusion/3",
        ),
        (
            "delete_indexer",
            json!({"id": 3}),
            "DELETE",
            "/api/v3/indexer/3",
        ),
        (
            "delete_notification",
            json!({"id": 3}),
            "DELETE",
            "/api/v3/notification/3",
        ),
        (
            "delete_quality_profile",
            json!({"id": 3}),
            "DELETE",
            "/api/v3/qualityprofile/3",
        ),
        (
            "delete_release_profile",
            json!({"id": 3}),
            "DELETE",
            "/api/v3/releaseprofile/3",
        ),
        (
            "delete_remote_path_mapping",
            json!({"id": 3}),
            "DELETE",
            "/api/v3/remotepathmapping/3",
        ),
        (
            "delete_root_folder",
            json!({"id": 3}),
            "DELETE",
            "/api/v3/rootfolder/3",
        ),
        ("delete_tag", json!({"id": 3}), "DELETE", "/api/v3/tag/3"),
        (
            "remove_blocklist_item",
            json!({"id": 3}),
            "DELETE",
            "/api/v3/blocklist/3",
        ),
        ("get_blocklist", json!({}), "GET", "/api/v3/blocklist"),
        ("get_command", json!({"id": 3}), "GET", "/api/v3/command/3"),
        (
            "get_custom_format",
            json!({"id": 3}),
            "GET",
            "/api/v3/customformat/3",
        ),
        (
            "get_custom_format_schema",
            json!({}),
            "GET",
            "/api/v3/customformat/schema",
        ),
        (
            "get_cutoff_unmet_episodes",
            json!({}),
            "GET",
            "/api/v3/wanted/cutoff",
        ),
        ("get_disk_space", json!({}), "GET", "/api/v3/diskspace"),
        (
            "get_download_client",
            json!({"id": 3}),
            "GET",
            "/api/v3/downloadclient/3",
        ),
        (
            "get_download_client_config",
            json!({}),
            "GET",
            "/api/v3/config/downloadclient",
        ),
        (
            "get_download_client_schema",
            json!({}),
            "GET",
            "/api/v3/downloadclient/schema",
        ),
        ("get_episode", json!({"id": 3}), "GET", "/api/v3/episode/3"),
        (
            "get_episode_file",
            json!({"id": 3}),
            "GET",
            "/api/v3/episodefile/3",
        ),
        (
            "get_history_since",
            json!({"date": "2026-01-01"}),
            "GET",
            "/api/v3/history/since?date=2026-01-01",
        ),
        (
            "get_import_list",
            json!({"id": 3}),
            "GET",
            "/api/v3/importlist/3",
        ),
        (
            "get_import_list_config",
            json!({}),
            "GET",
            "/api/v3/config/importlist",
        ),
        (
            "get_import_list_schema",
            json!({}),
            "GET",
            "/api/v3/importlist/schema",
        ),
        (
            "get_indexer_config",
            json!({}),
            "GET",
            "/api/v3/config/indexer",
        ),
        (
            "get_manual_import_candidates",
            json!({"folder": "/dl"}),
            "GET",
            "/api/v3/manualimport?",
        ),
        (
            "get_naming_config",
            json!({}),
            "GET",
            "/api/v3/config/naming",
        ),
        (
            "get_notification",
            json!({"id": 3}),
            "GET",
            "/api/v3/notification/3",
        ),
        (
            "get_quality_profile",
            json!({"id": 3}),
            "GET",
            "/api/v3/qualityprofile/3",
        ),
        (
            "get_quality_profile_schema",
            json!({}),
            "GET",
            "/api/v3/qualityprofile/schema",
        ),
        ("get_queue_status", json!({}), "GET", "/api/v3/queue/status"),
        (
            "get_root_folder",
            json!({"id": 3}),
            "GET",
            "/api/v3/rootfolder/3",
        ),
        (
            "get_scheduled_task",
            json!({"id": 3}),
            "GET",
            "/api/v3/system/task/3",
        ),
        (
            "get_series_folder",
            json!({"id": 3}),
            "GET",
            "/api/v3/series/3/folder",
        ),
        (
            "get_series_history",
            json!({"series_id": 3}),
            "GET",
            "/api/v3/history/series?seriesId=3",
        ),
        (
            "get_system_status",
            json!({}),
            "GET",
            "/api/v3/system/status",
        ),
        ("get_ui_config", json!({}), "GET", "/api/v3/config/ui"),
        ("get_updates", json!({}), "GET", "/api/v3/update"),
        ("list_backups", json!({}), "GET", "/api/v3/system/backup"),
        (
            "list_custom_formats",
            json!({}),
            "GET",
            "/api/v3/customformat",
        ),
        (
            "list_delay_profiles",
            json!({}),
            "GET",
            "/api/v3/delayprofile",
        ),
        (
            "list_download_clients",
            json!({}),
            "GET",
            "/api/v3/downloadclient",
        ),
        ("list_import_lists", json!({}), "GET", "/api/v3/importlist"),
        ("list_languages", json!({}), "GET", "/api/v3/language"),
        ("list_log_files", json!({}), "GET", "/api/v3/log/file"),
        (
            "list_notifications",
            json!({}),
            "GET",
            "/api/v3/notification",
        ),
        (
            "list_quality_definitions",
            json!({}),
            "GET",
            "/api/v3/qualitydefinition",
        ),
        (
            "list_release_profiles",
            json!({}),
            "GET",
            "/api/v3/releaseprofile",
        ),
        (
            "list_remote_path_mappings",
            json!({}),
            "GET",
            "/api/v3/remotepathmapping",
        ),
        (
            "list_scheduled_tasks",
            json!({}),
            "GET",
            "/api/v3/system/task",
        ),
        ("list_tag_details", json!({}), "GET", "/api/v3/tag/detail"),
        ("list_tags", json!({}), "GET", "/api/v3/tag"),
        (
            "rescan_series",
            json!({"series_id": 3}),
            "POST",
            "/api/v3/command",
        ),
        (
            "search_series",
            json!({"series_id": 3}),
            "POST",
            "/api/v3/command",
        ),
        (
            "update_custom_format",
            json!({"id": 3, "custom_format": {"name": "x"}}),
            "PUT",
            "/api/v3/customformat/3",
        ),
        (
            "update_download_client_config",
            json!({"config": {"id": 1}}),
            "PUT",
            "/api/v3/config/downloadclient/1",
        ),
        (
            "update_import_list",
            json!({"id": 3, "config": {"name": "x"}}),
            "PUT",
            "/api/v3/importlist/3",
        ),
        (
            "update_import_list_config",
            json!({"config": {"id": 1}}),
            "PUT",
            "/api/v3/config/importlist/1",
        ),
        (
            "update_indexer_config",
            json!({"config": {"id": 1}}),
            "PUT",
            "/api/v3/config/indexer/1",
        ),
        (
            "update_media_management_config",
            json!({"config": {"id": 1}}),
            "PUT",
            "/api/v3/config/mediamanagement/1",
        ),
        (
            "update_quality_definitions",
            json!({"definitions": [{"id": 1}]}),
            "PUT",
            "/api/v3/qualitydefinition/update",
        ),
        (
            "update_quality_profile",
            json!({"id": 3, "profile": {"name": "x"}}),
            "PUT",
            "/api/v3/qualityprofile/3",
        ),
        (
            "update_release_profile",
            json!({"id": 3, "release_profile": {"enabled": true}}),
            "PUT",
            "/api/v3/releaseprofile/3",
        ),
        (
            "update_tag",
            json!({"id": 3, "label": "x"}),
            "PUT",
            "/api/v3/tag/3",
        ),
    ];
    for (tool, args, method, url) in cases {
        let got = hits(tool, args, vec![reply_for(tool)]).await;
        assert!(
            got.len() == 1 && got[0].0 == method && got[0].1.starts_with(url),
            "{tool}: {got:?}"
        );
    }
}

#[tokio::test]
async fn test_tools_post_the_saved_provider_to_its_test_endpoint() {
    for (tool, base) in [
        ("test_download_client", "/api/v3/downloadclient"),
        ("test_import_list", "/api/v3/importlist"),
    ] {
        let got = hits(
            tool,
            json!({"id": 2}),
            vec![ok(json!({"id": 2})), ok(json!({}))],
        )
        .await;
        assert_eq!(got[0], ("GET".into(), format!("{base}/2")), "{tool}");
        assert_eq!(got[1], ("POST".into(), format!("{base}/test")), "{tool}");
    }
}
