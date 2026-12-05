use crate::prelude::*;
use crate::tools::shared::*;

fn profile_summary(p: &Value) -> Result<Value> {
    read(p, "id")?;
    let g = |k: &str| prop(p, k).cloned();
    let items_value = match prop(p, "items") {
        None | Some(Value::Null) => Value::Array(Vec::new()),
        Some(v) => v.clone(),
    };
    let mut allowed = Vec::new();
    for i in items(&items_value, "(p.items ?? [])", "filter")? {
        if truthy(&read(i, "allowed")?.cloned().unwrap_or(Value::Null)) {
            let name = match prop(i, "name") {
                Some(n) if !n.is_null() => n.clone(),
                _ => match chain(i, &["quality", "name"]) {
                    Some(n) if !n.is_null() => n.clone(),
                    _ => json!(""),
                },
            };
            allowed.push(name);
        }
    }
    Ok(Value::Object(prune(vec![
        ("id", g("id")),
        ("name", g("name")),
        ("upgradeAllowed", g("upgradeAllowed")),
        ("cutoff", g("cutoff")),
        ("minFormatScore", g("minFormatScore")),
        ("cutoffFormatScore", g("cutoffFormatScore")),
        ("allowedQualities", Some(Value::Array(allowed))),
    ])))
}

fn record_arg(description: &str) -> S {
    record().describe(description)
}

fn with_id(body: &Value, id: Value) -> Value {
    let mut m = spread(body);
    m.insert("id".into(), id);
    Value::Object(m)
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_quality_profiles",
        "List quality profiles with their id, name, cutoff and the qualities each one allows. Series are assigned a profile by id.",
        object(vec![("detailed", boolean().optional().describe("Include the full items and formatItems arrays (large payload)"))]),
        Ann::Read,
        |c, a| async move {
            let data = c.client.get("/api/v3/qualityprofile").await?;
            let count = length(&data)?;
            let profiles = if a.bool("detailed") == Some(true) {
                data
            } else {
                Value::Array(map_all(&data, "data", profile_summary)?)
            };
            let mut out = Map::new();
            if let Some(n) = count {
                out.insert("count".into(), n);
            }
            out.insert("profiles".into(), profiles);
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_quality_profile",
        "Get one quality profile in full, including every quality item and custom format score.",
        object(vec![("id", id_arg("Quality profile id"))]),
        Ann::Read,
        |c, a| async move {
            c.client
                .get(&format!("/api/v3/qualityprofile/{}", a.js("id")))
                .await
        },
    );

    r.tool(
        "get_quality_profile_schema",
        "Get a blank quality profile with every quality Sonarr knows about — the template for create_quality_profile.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move { c.client.get("/api/v3/qualityprofile/schema").await },
    );

    r.tool(
        "create_quality_profile",
        "Create a quality profile. Start from get_quality_profile_schema, set name, cutoff and which items are allowed.",
        object(vec![("profile", record_arg("Full quality profile object"))]),
        Ann::Write,
        |c, a| async move {
            c.client
                .post("/api/v3/qualityprofile", Some(&a.value("profile")))
                .await
        },
    );

    r.tool(
        "update_quality_profile",
        "Update a quality profile. Fetch it with get_quality_profile, change what you need and send the whole object back.",
        object(vec![
            ("id", id_arg("Quality profile id")),
            ("profile", record_arg("Full quality profile object including id")),
        ]),
        Ann::Update,
        |c, a| async move {
            let body = with_id(&a.value("profile"), a.value("id"));
            c.client
                .put(&format!("/api/v3/qualityprofile/{}", a.js("id")), Some(&body))
                .await
        },
    );

    r.tool(
        "delete_quality_profile",
        "Delete a quality profile. It must not be in use by any series.",
        object(vec![("id", id_arg("Quality profile id"))]),
        Ann::Delete,
        |c, a| async move {
            c.client
                .delete(&format!("/api/v3/qualityprofile/{}", a.js("id")), None)
                .await
        },
    );

    r.tool(
        "list_quality_definitions",
        "List quality definitions — the size limits (min, max, preferred MB per minute) Sonarr applies to each quality.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/qualitydefinition").await?;
            with_count(&data, "definitions")
        },
    );

    r.tool(
        "update_quality_definitions",
        "Update the size limits of one or more quality definitions. Send the full definition objects from list_quality_definitions with minSize, maxSize or preferredSize changed.",
        object(vec![("definitions", array(record()).describe("Full quality definition objects including id"))]),
        Ann::Update,
        |c, a| async move {
            c.client
                .put("/api/v3/qualitydefinition/update", Some(&a.value("definitions")))
                .await
        },
    );

    r.tool(
        "list_custom_formats",
        "List custom formats with their specifications. Custom format scores in a quality profile decide which releases are preferred.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/customformat").await?;
            with_count(&data, "customFormats")
        },
    );

    r.tool(
        "get_custom_format",
        "Get one custom format with its full specification list.",
        object(vec![("id", id_arg("Custom format id"))]),
        Ann::Read,
        |c, a| async move {
            c.client
                .get(&format!("/api/v3/customformat/{}", a.js("id")))
                .await
        },
    );

    r.tool(
        "get_custom_format_schema",
        "List the specification types a custom format can use (release title regex, size, language, quality modifier, ...) with their fields.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move { c.client.get("/api/v3/customformat/schema").await },
    );

    r.tool(
        "create_custom_format",
        "Create a custom format. Build the specifications from get_custom_format_schema.",
        object(vec![(
            "custom_format",
            record_arg("Full custom format object"),
        )]),
        Ann::Write,
        |c, a| async move {
            c.client
                .post("/api/v3/customformat", Some(&a.value("custom_format")))
                .await
        },
    );

    r.tool(
        "update_custom_format",
        "Update a custom format. Fetch it first and send the whole object back.",
        object(vec![
            ("id", id_arg("Custom format id")),
            (
                "custom_format",
                record_arg("Full custom format object including id"),
            ),
        ]),
        Ann::Update,
        |c, a| async move {
            let body = with_id(&a.value("custom_format"), a.value("id"));
            c.client
                .put(&format!("/api/v3/customformat/{}", a.js("id")), Some(&body))
                .await
        },
    );

    r.tool(
        "delete_custom_format",
        "Delete a custom format.",
        object(vec![("id", id_arg("Custom format id"))]),
        Ann::Delete,
        |c, a| async move {
            c.client
                .delete(&format!("/api/v3/customformat/{}", a.js("id")), None)
                .await
        },
    );

    r.tool(
        "list_release_profiles",
        "List release profiles — the required, ignored and preferred term rules applied to release titles.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/releaseprofile").await?;
            with_count(&data, "releaseProfiles")
        },
    );

    r.tool(
        "create_release_profile",
        "Create a release profile, e.g. { name, enabled: true, required: [], ignored: ['x265'], indexerId: 0, tags: [] }.",
        object(vec![("release_profile", record_arg("Full release profile object"))]),
        Ann::Write,
        |c, a| async move {
            c.client
                .post("/api/v3/releaseprofile", Some(&a.value("release_profile")))
                .await
        },
    );

    r.tool(
        "update_release_profile",
        "Update a release profile. Fetch it from list_release_profiles and send the whole object back.",
        object(vec![
            ("id", id_arg("Release profile id")),
            ("release_profile", record_arg("Full release profile object including id")),
        ]),
        Ann::Update,
        |c, a| async move {
            let body = with_id(&a.value("release_profile"), a.value("id"));
            c.client
                .put(&format!("/api/v3/releaseprofile/{}", a.js("id")), Some(&body))
                .await
        },
    );

    r.tool(
        "delete_release_profile",
        "Delete a release profile.",
        object(vec![("id", id_arg("Release profile id"))]),
        Ann::Delete,
        |c, a| async move {
            c.client
                .delete(&format!("/api/v3/releaseprofile/{}", a.js("id")), None)
                .await
        },
    );

    r.tool(
        "list_delay_profiles",
        "List delay profiles — how long Sonarr waits for a better release before grabbing, per protocol and tag.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/delayprofile").await?;
            with_count(&data, "delayProfiles")
        },
    );

    r.tool(
        "list_languages",
        "List the languages Sonarr knows, with the ids used in language profiles and episode file edits.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/language").await?;
            with_count(&data, "languages")
        },
    );
}
