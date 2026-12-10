mod common;
use common::*;
use serde_json::json;
use sonarr_mcp::registry::Ann;
use sonarr_mcp::server::build_registry;
use std::collections::HashSet;

async fn registry() -> (wiremock::MockServer, sonarr_mcp::registry::Registry) {
    let s = wiremock::MockServer::start().await;
    let r = build_registry(ctx_for(&s));
    (s, r)
}

#[tokio::test]
async fn registers_every_tool_group_without_name_collisions() {
    let (_s, r) = registry().await;
    let names = r.names();
    log_tools(&names);
    let unique: HashSet<_> = names.iter().collect();
    assert_eq!(unique.len(), names.len());
    assert_eq!(names.len(), 136);
    for expected in [
        "list_series",
        "add_series",
        "get_calendar",
        "get_queue",
        "search_releases",
        "list_indexers",
        "get_system_status",
    ] {
        assert!(names.contains(&expected), "{expected}");
    }
}

#[tokio::test]
async fn gives_every_tool_annotations_that_match_what_it_does() {
    let (_s, r) = registry().await;
    for e in r.entries() {
        let name = e.name.as_str();
        let starts =
            |prefixes: &[&str]| prefixes.iter().any(|p| name.starts_with(&format!("{p}_")));
        if starts(&["list", "get", "lookup", "parse"]) {
            assert_eq!(e.ann, Ann::Read, "{name}");
        }
        if starts(&["delete", "remove"]) {
            assert_eq!(e.ann, Ann::Delete, "{name}");
        }
        if starts(&["add", "create", "grab", "refresh", "rescan"]) {
            assert_eq!(e.ann, Ann::Write, "{name}");
        }
        if starts(&["update", "set"]) {
            assert_eq!(e.ann, Ann::Update, "{name}");
        }
        if name.starts_with("test_") {
            assert_eq!(e.ann, Ann::Write, "{name}");
        }
    }
    for name in ["run_command", "restart_sonarr", "mark_history_item_failed"] {
        assert_eq!(r.entry(name).unwrap().ann, Ann::Destructive, "{name}");
    }
}

#[tokio::test]
async fn annotation_presets_serialize_like_the_original_hints() {
    let (_s, r) = registry().await;
    let hints = |name: &str| serde_json::to_value(r.entry(name).unwrap().ann.to_tool()).unwrap();
    assert_eq!(hints("list_series"), json!({"readOnlyHint": true}));
    assert_eq!(
        hints("add_series"),
        json!({"readOnlyHint": false, "destructiveHint": false})
    );
    assert_eq!(
        hints("update_series"),
        json!({"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true})
    );
    assert_eq!(
        hints("delete_series"),
        json!({"readOnlyHint": false, "destructiveHint": true, "idempotentHint": true})
    );
    assert_eq!(
        hints("run_command"),
        json!({"readOnlyHint": false, "destructiveHint": true})
    );
}

#[tokio::test]
async fn only_accepts_positive_integers_for_ids_that_end_up_in_a_url_path() {
    let (s, r) = registry().await;
    let mut checked = 0;
    for e in r.entries() {
        let schema = serde_json::Value::Object(e.schema.input_schema());
        if schema["properties"].get("id").is_none() {
            continue;
        }
        checked += 1;
        for bad in [
            json!("../host/1"),
            json!("1"),
            json!(0),
            json!(-3),
            json!(2.5),
        ] {
            let out = r
                .call(&e.name, json!({"id": bad}).as_object().cloned())
                .await;
            assert!(out.is_error, "{} accepted {bad}", e.name);
            assert!(out.text.starts_with("MCP error -32602"), "{}", e.name);
            assert!(out.text.contains(" at id"), "{}: {}", e.name, out.text);
        }
    }
    assert!(checked > 40);
    assert!(s.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn reports_unknown_tools_and_invalid_arguments_as_tool_errors() {
    let (_s, r) = registry().await;
    let out = r.call("nonexistent", None).await;
    assert!(out.is_error);
    assert_eq!(out.text, "MCP error -32602: Tool nonexistent not found");
    let out = r
        .call("get_series", json!({"id": "a"}).as_object().cloned())
        .await;
    assert_eq!(
        out.text,
        "MCP error -32602: Input validation error: Invalid arguments for tool get_series: Invalid input: expected number, received string at id"
    );
}

#[tokio::test]
async fn tool_names_are_stable_and_ordered_by_group() {
    let (_s, r) = registry().await;
    let names = r.names();
    let at = |n: &str| names.iter().position(|x| *x == n).unwrap();
    assert!(at("list_series") < at("list_episodes"));
    assert!(at("list_episodes") < at("get_calendar"));
    assert!(at("get_calendar") < at("get_queue"));
    assert!(at("list_indexers") < at("list_root_folders"));
    assert!(at("get_naming_config") < at("get_system_status"));
}
