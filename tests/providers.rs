mod common;
use common::*;
use serde_json::{json, Value};
use sonarr_mcp::tools::providers::register;

#[tokio::test]
async fn registers_the_same_seven_tools_for_every_provider_kind() {
    let e = env(register).await;
    let names = e.registry.names();
    for (singular, plural) in [
        ("indexer", "indexers"),
        ("download_client", "download_clients"),
        ("import_list", "import_lists"),
        ("notification", "notifications"),
    ] {
        assert!(names.contains(&format!("list_{plural}").as_str()));
        for verb in ["get", "create", "update", "delete", "test"] {
            assert!(names.contains(&format!("{verb}_{singular}").as_str()));
        }
        assert!(names.contains(&format!("get_{singular}_schema").as_str()));
    }
}

#[tokio::test]
async fn list_indexers_strips_the_fields_and_presets_arrays() {
    let e = env(register).await;
    e.script(vec![ok(
        json!([{"id": 1, "name": "NZBgeek", "fields": [{"name": "apiKey"}], "presets": [{}]}]),
    )])
    .await;
    let res = e.call("list_indexers", json!({})).await;
    assert_eq!(e.url(0).await, "/api/v3/indexer");
    assert_eq!(
        parsed(&res)["indexers"][0],
        json!({"id": 1, "name": "NZBgeek"})
    );
}

#[tokio::test]
async fn get_indexer_schema_lists_implementations_or_one_schema_when_filtered() {
    let e = env(register).await;
    let schema = json!([
        {"implementation": "Newznab", "implementationName": "Newznab", "fields": [{"name": "baseUrl"}]},
        {"implementation": "Torznab", "implementationName": "Torznab", "fields": []}
    ]);
    e.script(vec![ok(schema.clone()), ok(schema)]).await;
    assert_eq!(
        parsed(&e.call("get_indexer_schema", json!({})).await)["count"],
        2
    );
    let filtered = parsed(
        &e.call("get_indexer_schema", json!({"implementation": "newznab"}))
            .await,
    );
    assert_eq!(filtered["count"], 1);
    assert_eq!(
        filtered["schemas"][0]["fields"],
        json!([{"name": "baseUrl"}])
    );
}

#[tokio::test]
async fn update_download_client_forces_the_id_into_the_body() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "update_download_client",
        json!({"id": 4, "config": {"name": "sab", "id": 99}}),
    )
    .await;
    assert_eq!(e.method(0).await, "PUT");
    assert_eq!(e.url(0).await, "/api/v3/downloadclient/4");
    assert_eq!(e.body(0).await.unwrap(), json!({"name": "sab", "id": 4}));
}

#[tokio::test]
async fn test_notification_fetches_the_saved_config_when_only_an_id_is_given() {
    let e = env(register).await;
    e.script(vec![ok(json!({"id": 2, "name": "discord"})), ok(json!({}))])
        .await;
    e.call("test_notification", json!({"id": 2})).await;
    assert_eq!(e.url(0).await, "/api/v3/notification/2");
    assert_eq!(e.url(1).await, "/api/v3/notification/test");
    assert_eq!(
        e.body(1).await.unwrap(),
        json!({"id": 2, "name": "discord"})
    );
}

#[tokio::test]
async fn get_indexer_redacts_private_and_secret_looking_fields() {
    let e = env(register).await;
    e.script(vec![ok(json!({
        "id": 1,
        "name": "NZBgeek",
        "fields": [
            {"name": "baseUrl", "value": "https://api.nzbgeek.info", "privacy": "normal"},
            {"name": "apiKey", "value": "geek-key", "privacy": "apiKey"},
            {"name": "username", "value": "bob", "privacy": "userName"},
            {"name": "password", "value": "********", "privacy": "password"},
            {"name": "passkey", "value": "pass-key"},
            {"name": "cookie", "value": "uid=1; pass=abc", "privacy": "normal"},
            {"name": "accessToken", "value": "tok-1"},
            {"name": "webHookUrl", "value": "https://discord.com/api/webhooks/1/abc"},
            {"name": "feedUrl", "value": "https://u:p@tracker.example/rss?apikey=qs-key&t=tv"},
            {"name": "categories", "value": [5030, 5040], "privacy": "normal"},
            {"name": "additionalParameters", "privacy": "normal"},
            {"name": "emptySecret", "value": "", "privacy": "password"}
        ]
    }))])
    .await;
    let res = e.call("get_indexer", json!({"id": 1})).await;
    for secret in [
        "geek-key",
        "bob",
        "pass-key",
        "pass=abc",
        "tok-1",
        "webhooks/1/abc",
        "u:p@",
        "qs-key",
    ] {
        assert!(!res.text.contains(secret), "{secret}");
    }
    let fields: Vec<(String, Value)> = parsed(&res)["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["name"].as_str().unwrap().to_string(),
                f.get("value").cloned().unwrap_or(Value::Null),
            )
        })
        .collect();
    let get = |n: &str| fields.iter().find(|f| f.0 == n).unwrap().1.clone();
    assert_eq!(get("baseUrl"), json!("https://api.nzbgeek.info"));
    for n in [
        "apiKey",
        "username",
        "password",
        "passkey",
        "cookie",
        "accessToken",
        "webHookUrl",
    ] {
        assert_eq!(get(n), json!("[redacted]"), "{n}");
    }
    assert_eq!(
        get("feedUrl"),
        json!("https://[redacted]@tracker.example/rss?apikey=[redacted]&t=tv")
    );
    assert_eq!(get("categories"), json!([5030, 5040]));
    assert_eq!(get("additionalParameters"), Value::Null);
    assert_eq!(get("emptySecret"), json!(""));
}

#[tokio::test]
async fn schema_create_update_and_test_output_is_redacted_too() {
    let e = env(register).await;
    let resource =
        json!({"id": 3, "fields": [{"name": "apiKey", "value": "leak", "privacy": "apiKey"}]});
    let cases = [
        (
            "get_notification_schema",
            json!({"implementation": "Discord"}),
            json!([{"implementation": "Discord", "presets": [resource.clone()], "fields": resource["fields"].clone()}]),
        ),
        (
            "create_notification",
            json!({"config": {"name": "n"}}),
            resource.clone(),
        ),
        (
            "update_notification",
            json!({"id": 3, "config": {"name": "n"}}),
            resource.clone(),
        ),
        (
            "test_notification",
            json!({"config": {"name": "n"}}),
            resource.clone(),
        ),
    ];
    for (tool, args, response) in cases {
        e.script(vec![ok(response)]).await;
        let res = e.call(tool, args).await;
        assert!(!res.is_error, "{tool}: {}", res.text);
        assert!(!res.text.contains("leak"), "{tool}");
        assert!(res.text.contains("[redacted]"), "{tool}");
        e.server.reset().await;
    }
}

#[tokio::test]
async fn update_indexer_swaps_redacted_placeholders_for_the_stored_values() {
    let e = env(register).await;
    e.script(vec![
        ok(json!({
            "id": 1,
            "name": "old",
            "fields": [
                {"name": "baseUrl", "value": "https://old.example"},
                {"name": "apiKey", "value": "stored-key", "privacy": "apiKey"},
                {"name": "feedUrl", "value": "https://u:p@tracker.example/rss"}
            ]
        })),
        ok(json!({"id": 1})),
    ])
    .await;
    e.call(
        "update_indexer",
        json!({
            "id": 1,
            "config": {
                "id": 1,
                "name": "new",
                "fields": [
                    {"name": "baseUrl", "value": "https://new.example"},
                    {"name": "apiKey", "value": "[redacted]", "privacy": "apiKey"},
                    {"name": "feedUrl", "value": "https://[redacted]@tracker.example/rss"}
                ]
            }
        }),
    )
    .await;
    assert_eq!(e.url(0).await, "/api/v3/indexer/1");
    assert_eq!(e.method(1).await, "PUT");
    assert_eq!(
        e.body(1).await.unwrap(),
        json!({
            "id": 1,
            "name": "new",
            "fields": [
                {"name": "baseUrl", "value": "https://new.example"},
                {"name": "apiKey", "value": "stored-key", "privacy": "apiKey"},
                {"name": "feedUrl", "value": "https://u:p@tracker.example/rss"}
            ]
        })
    );
}

#[tokio::test]
async fn update_indexer_sends_new_secrets_through_unchanged_without_an_extra_read() {
    let e = env(register).await;
    e.script(vec![ok(json!({"id": 1}))]).await;
    let config = json!({"id": 1, "fields": [{"name": "apiKey", "value": "brand-new"}]});
    e.call("update_indexer", json!({"id": 1, "config": config.clone()}))
        .await;
    assert_eq!(e.requests().await.len(), 1);
    assert_eq!(e.body(0).await.unwrap(), config);
}

#[tokio::test]
async fn never_writes_a_placeholder_that_has_no_stored_value() {
    let e = env(register).await;
    e.script(vec![ok(json!({"id": 1, "fields": []}))]).await;
    let update = e
        .call(
            "update_indexer",
            json!({"id": 1, "config": {"fields": [{"name": "apiKey", "value": "[redacted]"}]}}),
        )
        .await;
    assert!(update.is_error);
    assert_eq!(e.requests().await.len(), 1);
    assert_eq!(e.method(0).await, "GET");

    let create = e
        .call(
            "create_indexer",
            json!({"config": {"fields": [{"name": "apiKey", "value": "[redacted]"}]}}),
        )
        .await;
    assert!(create.is_error);
    let draft = e
        .call(
            "test_indexer",
            json!({"config": {"fields": [{"name": "apiKey", "value": "[redacted]"}]}}),
        )
        .await;
    assert!(draft.is_error);
    assert_eq!(e.requests().await.len(), 1);
}

#[tokio::test]
async fn test_indexer_resolves_placeholders_in_a_draft_of_a_saved_provider() {
    let e = env(register).await;
    e.script(vec![
        ok(json!({"id": 5, "fields": [{"name": "apiKey", "value": "stored"}]})),
        ok(json!({})),
    ])
    .await;
    e.call(
        "test_indexer",
        json!({"config": {"id": 5, "fields": [{"name": "apiKey", "value": "[redacted]"}]}}),
    )
    .await;
    assert_eq!(e.url(0).await, "/api/v3/indexer/5");
    assert_eq!(
        e.body(1).await.unwrap(),
        json!({"id": 5, "fields": [{"name": "apiKey", "value": "stored"}]})
    );
}

#[tokio::test]
async fn test_import_list_requires_an_id_or_a_config() {
    let e = env(register).await;
    let res = e.call("test_import_list", json!({})).await;
    assert!(res.is_error);
    assert!(e.requests().await.is_empty());
}
