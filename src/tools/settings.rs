use crate::prelude::*;

struct Kind {
    path: &'static str,
    name: &'static str,
    label: &'static str,
    writable: bool,
}

const KINDS: [Kind; 7] = [
    Kind {
        path: "naming",
        name: "naming_config",
        label: "file and folder naming",
        writable: true,
    },
    Kind {
        path: "mediamanagement",
        name: "media_management_config",
        label: "media management (import, file handling, permissions)",
        writable: true,
    },
    Kind {
        path: "indexer",
        name: "indexer_config",
        label: "indexer (RSS interval, retention, availability delay)",
        writable: true,
    },
    Kind {
        path: "downloadclient",
        name: "download_client_config",
        label: "download client (completed and failed download handling)",
        writable: true,
    },
    Kind {
        path: "importlist",
        name: "import_list_config",
        label: "import list",
        writable: true,
    },
    Kind {
        path: "host",
        name: "host_config",
        label: "host (port, URL base, proxy, logging)",
        writable: false,
    },
    Kind {
        path: "ui",
        name: "ui_config",
        label: "UI (date format, first day of week)",
        writable: false,
    },
];

fn object_entries(value: &Value) -> Result<Vec<(String, Value)>> {
    match value {
        Value::Null => Err(Error::named(
            "TypeError",
            "Cannot convert undefined or null to object",
        )),
        other => Ok(spread(other).into_iter().collect()),
    }
}

pub fn register(r: &mut Registry) {
    for kind in KINDS {
        let Kind {
            path,
            name,
            label,
            writable,
        } = kind;

        r.tool(
            format!("get_{name}"),
            format!("Get the {label} configuration. Secret values (API key, passwords) are returned as '{REDACTED}'."),
            object(vec![]),
            Ann::Read,
            move |c, _a| async move {
                let data = c.client.get(&format!("/api/v3/config/{path}")).await?;
                Ok(redact_secrets(&data))
            },
        );

        if !writable {
            continue;
        }

        r.tool(
            format!("update_{name}"),
            format!("Update the {label} configuration. Fetch it with get_{name} first, change what you need and send the whole object back."),
            object(vec![("config", record().describe("Full configuration object including id"))]),
            Ann::Update,
            move |c, a| async move {
                let config = a.record("config");
                let id = match config.get("id") {
                    Some(v) if !v.is_null() => v.clone(),
                    _ => json!(1),
                };
                if !is_positive_int(&id) {
                    return Err(Error::new("config.id must be a positive integer"));
                }
                if has_redacted(&Value::Object(config.clone())) {
                    return Err(Error::new(format!(
                        "The config contains {REDACTED} placeholders; refusing to save them."
                    )));
                }
                let mut body = config;
                body.insert("id".into(), id.clone());
                let res = c
                    .client
                    .put(
                        &format!("/api/v3/config/{path}/{}", to_js_string(&id)),
                        Some(&Value::Object(body)),
                    )
                    .await?;
                Ok(redact_secrets(&res))
            },
        );
    }

    r.tool(
        "get_naming_examples",
        "Preview the filenames a naming format would produce, without saving it. Pass a naming config object to try a draft format.",
        object(vec![("config", record().optional().describe("Draft naming config; the saved one is used when omitted"))]),
        Ann::Read,
        |c, a| async move {
            let body = match a.get("config") {
                Some(config) => config.clone(),
                None => c.client.get("/api/v3/config/naming").await?,
            };
            let mut pairs = Vec::new();
            for (k, v) in object_entries(&body)? {
                if v.is_null() {
                    continue;
                }
                pairs.push(format!(
                    "{}={}",
                    crate::js::form_encode(&k),
                    crate::js::form_encode(&to_js_string(&v))
                ));
            }
            c.client
                .get(&format!("/api/v3/config/naming/examples?{}", pairs.join("&")))
                .await
        },
    );
}
