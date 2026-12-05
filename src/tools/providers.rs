use crate::prelude::*;
use crate::tools::shared::*;

struct Kind {
    path: &'static str,
    singular: &'static str,
    plural: &'static str,
    label: &'static str,
    extra: &'static str,
}

const KINDS: [Kind; 4] = [
    Kind {
        path: "indexer",
        singular: "indexer",
        plural: "indexers",
        label: "indexer",
        extra: "enableRss, enableAutomaticSearch, enableInteractiveSearch, priority, protocol",
    },
    Kind {
        path: "downloadclient",
        singular: "download_client",
        plural: "download_clients",
        label: "download client",
        extra: "enable, protocol, priority, removeCompletedDownloads, removeFailedDownloads",
    },
    Kind {
        path: "importlist",
        singular: "import_list",
        plural: "import_lists",
        label: "import list",
        extra: "enableAutomaticAdd, shouldMonitor, rootFolderPath, qualityProfileId, seriesType",
    },
    Kind {
        path: "notification",
        singular: "notification",
        plural: "notifications",
        label: "notification connection",
        extra: "onGrab, onDownload, onUpgrade, onHealthIssue and the other event toggles",
    },
];

fn summarize_provider(p: &Value) -> Result<Value> {
    if p.is_null() {
        return Err(Error::named(
            "TypeError",
            "Cannot destructure property 'fields' of 'p' as it is null.",
        ));
    }
    let rest: Map<String, Value> = spread(p)
        .into_iter()
        .filter(|(k, _)| k != "fields" && k != "presets")
        .collect();
    Ok(redact_provider(&Value::Object(rest)))
}

async fn with_stored_secrets(
    client: &SonarrClient,
    path: &str,
    config: &Map<String, Value>,
    id: Option<&Value>,
) -> Result<Map<String, Value>> {
    if !has_redacted(&Value::Object(config.clone())) {
        return Ok(config.clone());
    }
    let Some(id) = id.filter(|v| is_positive_int(v)) else {
        return Err(Error::new(format!(
            "The config contains {REDACTED} placeholders and there is no saved provider to take the values from. Replace them with the real values."
        )));
    };
    let stored = client
        .get(&format!("/api/v3/{path}/{}", to_js_string(id)))
        .await?;
    restore_redacted(config, &stored)
}

pub fn register(r: &mut Registry) {
    for kind in KINDS {
        let Kind {
            path,
            singular,
            plural,
            label,
            extra,
        } = kind;
        let id_schema = || id_arg(&format!("{label} id"));

        r.tool(
            format!("list_{plural}"),
            format!("List the configured {label}s. The 'fields' array is omitted here — use get_{singular} for it."),
            object(vec![]),
            Ann::Read,
            move |c, _a| async move {
                let data = c.client.get(&format!("/api/v3/{path}")).await?;
                let count = length(&data)?;
                let rows = Value::Array(map_all(&data, "data", summarize_provider)?);
                let mut out = Map::new();
                if let Some(n) = count {
                    out.insert("count".into(), n);
                }
                out.insert(plural.into(), rows);
                Ok(Value::Object(out))
            },
        );

        r.tool(
            format!("get_{singular}"),
            format!("Get one {label} including its full 'fields' array (the implementation-specific settings). Secret values (API keys, passwords, tokens, credentials inside URLs) are returned as '{REDACTED}'."),
            object(vec![("id", id_schema())]),
            Ann::Read,
            move |c, a| async move {
                let data = c
                    .client
                    .get(&format!("/api/v3/{path}/{}", a.js("id")))
                    .await?;
                Ok(redact_provider(&data))
            },
        );

        r.tool(
            format!("get_{singular}_schema"),
            format!("List every {label} implementation Sonarr supports, with the fields each one takes. Use this as the template for create_{singular}."),
            object(vec![("implementation", string().optional().describe("Only the schema for this implementation, e.g. 'Newznab' or 'QBittorrent'"))]),
            Ann::Read,
            move |c, a| async move {
                let data = c.client.get(&format!("/api/v3/{path}/schema")).await?;
                if let Some(implementation) = a.str("implementation").filter(|s| !s.is_empty()) {
                    let q = implementation.to_lowercase();
                    let lower = |s: &Value, key: &str| -> Result<String> {
                        Ok(match read(s, key)? {
                            None | Some(Value::Null) => String::new(),
                            Some(v) => to_js_string(v).to_lowercase(),
                        })
                    };
                    let matched = filter_rows(&data, "data", |s| {
                        Ok(lower(s, "implementation")? == q || lower(s, "implementationName")? == q)
                    })?;
                    let count = length(&matched)?;
                    let mut out = Map::new();
                    if let Some(n) = count {
                        out.insert("count".into(), n);
                    }
                    out.insert("schemas".into(), redact_provider(&matched));
                    return Ok(Value::Object(out));
                }
                let count = length(&data)?;
                let mut rows = Vec::new();
                for s in items(&data, "data", "map")? {
                    read(s, "implementation")?;
                    let g = |k: &str| prop(s, k).cloned();
                    rows.push(Value::Object(prune(vec![
                        ("implementation", g("implementation")),
                        ("implementationName", g("implementationName")),
                        ("configContract", g("configContract")),
                        ("infoLink", g("infoLink")),
                    ])));
                }
                let mut out = Map::new();
                if let Some(n) = count {
                    out.insert("count".into(), n);
                }
                out.insert("implementations".into(), Value::Array(rows));
                Ok(Value::Object(out))
            },
        );

        r.tool(
            format!("create_{singular}"),
            format!("Add a new {label}. Build the body from get_{singular}_schema: it needs name, implementation, configContract and the fields array, plus {extra}. Secrets must be real values — '{REDACTED}' placeholders are rejected."),
            object(vec![("config", record().describe(format!("Full {label} resource object, based on the schema")))]),
            Ann::Write,
            move |c, a| async move {
                let config = a.value("config");
                if has_redacted(&config) {
                    return Err(Error::new(format!(
                        "The config contains {REDACTED} placeholders. Replace them with the real values."
                    )));
                }
                let res = c
                    .client
                    .post(&format!("/api/v3/{path}"), Some(&config))
                    .await?;
                Ok(redact_provider(&res))
            },
        );

        r.tool(
            format!("update_{singular}"),
            format!("Update an existing {label}. Fetch it with get_{singular} first, change what you need and send the whole object back. Leave '{REDACTED}' values untouched to keep the stored secret; they are replaced with the stored value before saving."),
            object(vec![
                ("id", id_schema()),
                ("config", record().describe(format!("Full {label} resource object including id"))),
            ]),
            Ann::Update,
            move |c, a| async move {
                let id = a.value("id");
                let mut body =
                    with_stored_secrets(&c.client, path, &a.record("config"), Some(&id)).await?;
                body.insert("id".into(), id);
                let res = c
                    .client
                    .put(
                        &format!("/api/v3/{path}/{}", a.js("id")),
                        Some(&Value::Object(body)),
                    )
                    .await?;
                Ok(redact_provider(&res))
            },
        );

        r.tool(
            format!("delete_{singular}"),
            format!("Delete a {label}."),
            object(vec![("id", id_schema())]),
            Ann::Delete,
            move |c, a| async move {
                c.client
                    .delete(&format!("/api/v3/{path}/{}", a.js("id")), None)
                    .await
            },
        );

        r.tool(
            format!("test_{singular}"),
            format!("Test a {label} configuration without saving it. Pass a config object to test a draft, or an id to test an existing one. A draft may keep '{REDACTED}' values only when it carries the id of a saved {label}."),
            object(vec![
                ("id", id_schema().optional().describe(format!("Existing {label} id to test"))),
                ("config", record().optional().describe("Draft resource object to test instead")),
            ]),
            Ann::Write,
            move |c, a| async move {
                let body = match a.get("config") {
                    None => {
                        if !a.has("id") {
                            return Err(Error::new("Pass either id or config"));
                        }
                        c.client
                            .get(&format!("/api/v3/{path}/{}", a.js("id")))
                            .await?
                    }
                    Some(Value::Object(config)) => {
                        let id = match config.get("id") {
                            Some(v) if !v.is_null() => Some(v.clone()),
                            _ => a.get("id").cloned(),
                        };
                        Value::Object(
                            with_stored_secrets(&c.client, path, config, id.as_ref()).await?,
                        )
                    }
                    Some(_) => Value::Null,
                };
                let res = c
                    .client
                    .post(&format!("/api/v3/{path}/test"), Some(&body))
                    .await?;
                Ok(redact_provider(&res))
            },
        );
    }
}
