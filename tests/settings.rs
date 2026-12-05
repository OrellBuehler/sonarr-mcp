mod common;
use common::*;
use serde_json::json;
use sonarr_mcp::tools::settings::register;

#[tokio::test]
async fn exposes_read_only_tools_for_host_and_ui_config() {
    let e = env(register).await;
    let names = e.registry.names();
    assert!(names.contains(&"get_host_config"));
    assert!(!names.contains(&"update_host_config"));
    assert!(names.contains(&"get_ui_config"));
    assert!(!names.contains(&"update_ui_config"));
}

#[tokio::test]
async fn get_media_management_config_hits_the_config_endpoint() {
    let e = env(register).await;
    e.script(vec![ok(json!({"id": 1}))]).await;
    e.call("get_media_management_config", json!({})).await;
    assert_eq!(e.url(0).await, "/api/v3/config/mediamanagement");
}

#[tokio::test]
async fn update_naming_config_puts_to_the_id_from_the_config_defaulting_to_1() {
    let e = env(register).await;
    e.script(vec![ok(json!({})), ok(json!({}))]).await;
    e.call(
        "update_naming_config",
        json!({"config": {"renameEpisodes": true}}),
    )
    .await;
    assert_eq!(e.method(0).await, "PUT");
    assert_eq!(e.url(0).await, "/api/v3/config/naming/1");
    assert_eq!(
        e.body(0).await.unwrap(),
        json!({"renameEpisodes": true, "id": 1})
    );

    e.call(
        "update_naming_config",
        json!({"config": {"id": 7, "renameEpisodes": false}}),
    )
    .await;
    assert_eq!(e.url(1).await, "/api/v3/config/naming/7");
}

#[tokio::test]
async fn get_host_config_redacts_the_api_key_and_passwords() {
    let e = env(register).await;
    e.script(vec![ok(json!({
        "id": 1,
        "port": 8989,
        "username": "admin",
        "authenticationMethod": "forms",
        "apiKey": "0123456789abcdef",
        "password": "hunter2",
        "passwordConfirmation": "hunter2",
        "proxyPassword": "proxy-secret",
        "sslCertPassword": "cert-secret",
        "applicationUrl": "https://user:pw@media.example.com/sonarr",
        "proxyUsername": ""
    }))])
    .await;
    let res = e.call("get_host_config", json!({})).await;
    for secret in [
        "0123456789abcdef",
        "hunter2",
        "proxy-secret",
        "cert-secret",
        "pw@",
    ] {
        assert!(!res.text.contains(secret), "{secret}");
    }
    assert_eq!(
        parsed(&res),
        json!({
            "id": 1,
            "port": 8989,
            "username": "admin",
            "authenticationMethod": "forms",
            "apiKey": "[redacted]",
            "password": "[redacted]",
            "passwordConfirmation": "[redacted]",
            "proxyPassword": "[redacted]",
            "sslCertPassword": "[redacted]",
            "applicationUrl": "https://[redacted]@media.example.com/sonarr",
            "proxyUsername": ""
        })
    );
}

#[tokio::test]
async fn update_config_tools_reject_an_id_that_is_not_a_positive_integer() {
    let e = env(register).await;
    for id in [
        json!("../host/1"),
        json!("1/../../host/1"),
        json!("1"),
        json!(0),
        json!(-1),
        json!(1.5),
        json!({"a": 1}),
    ] {
        let res = e
            .call(
                "update_naming_config",
                json!({"config": {"id": id, "apiKey": "x"}}),
            )
            .await;
        assert!(res.is_error);
        assert!(
            res.text.contains("config.id must be a positive integer"),
            "{}",
            res.text
        );
    }
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn update_config_tools_refuse_to_save_redacted_placeholders() {
    let e = env(register).await;
    let res = e
        .call(
            "update_indexer_config",
            json!({"config": {"id": 1, "something": "[redacted]"}}),
        )
        .await;
    assert!(res.is_error);
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn get_naming_examples_loads_the_saved_config_when_no_draft_is_given() {
    let e = env(register).await;
    e.script(vec![
        ok(json!({"id": 1, "renameEpisodes": true})),
        ok(json!({"singleEpisodeExample": "x"})),
    ])
    .await;
    e.call("get_naming_examples", json!({})).await;
    assert_eq!(e.url(0).await, "/api/v3/config/naming");
    assert_eq!(
        e.url(1).await,
        "/api/v3/config/naming/examples?id=1&renameEpisodes=true"
    );
}
