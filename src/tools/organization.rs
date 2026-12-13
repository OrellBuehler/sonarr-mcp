use crate::prelude::*;
use crate::tools::shared::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "list_root_folders",
        "List root folders with their free space and any unmapped folders sitting in them. add_series needs one of these paths.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/rootfolder").await?;
            let count = length(&data)?;
            let mut rows = Vec::new();
            for f in items(&data, "data", "map")? {
                read(f, "id")?;
                let g = |k: &str| prop(f, k).cloned();
                let unmapped = match prop(f, "unmappedFolders") {
                    None | Some(Value::Null) => Some(json!(0)),
                    Some(v) => length(v)?,
                };
                rows.push(Value::Object(prune(vec![
                    ("id", g("id")),
                    ("path", g("path")),
                    ("accessible", g("accessible")),
                    ("freeSpace", g("freeSpace")),
                    ("unmappedFolderCount", unmapped),
                ])));
            }
            let mut out = Map::new();
            if let Some(n) = count {
                out.insert("count".into(), n);
            }
            out.insert("rootFolders".into(), Value::Array(rows));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_root_folder",
        "Get one root folder including the full list of unmapped folders — series folders on disk that are not in the library.",
        object(vec![("id", id_arg("Root folder id"))]),
        Ann::Read,
        |c, a| async move {
            c.client
                .get(&format!("/api/v3/rootfolder/{}", a.js("id")))
                .await
        },
    );

    r.tool(
        "add_root_folder",
        "Add a root folder. The path must exist and be writable by Sonarr.",
        object(vec![(
            "path",
            string().describe("Absolute path as Sonarr sees it, e.g. '/tv'"),
        )]),
        Ann::Write,
        |c, a| async move {
            let body = json!({"path": a.value("path")});
            c.client.post("/api/v3/rootfolder", Some(&body)).await
        },
    );

    r.tool(
        "delete_root_folder",
        "Remove a root folder from Sonarr. Files on disk are not touched.",
        object(vec![("id", id_arg("Root folder id"))]),
        Ann::Delete,
        |c, a| async move {
            c.client
                .delete(&format!("/api/v3/rootfolder/{}", a.js("id")), None)
                .await
        },
    );

    r.tool(
        "list_tags",
        "List tags with their ids and labels. Tags link series to delay profiles, release profiles, indexers and notifications.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/tag").await?;
            with_count(&data, "tags")
        },
    );

    r.tool(
        "list_tag_details",
        "List tags together with everything using them — series ids, indexer ids, notification ids and profile ids.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/tag/detail").await?;
            with_count(&data, "tags")
        },
    );

    r.tool(
        "create_tag",
        "Create a tag.",
        object(vec![(
            "label",
            string().describe("Tag label, e.g. 'anime'"),
        )]),
        Ann::Write,
        |c, a| async move {
            let body = json!({"label": a.value("label")});
            c.client.post("/api/v3/tag", Some(&body)).await
        },
    );

    r.tool(
        "update_tag",
        "Rename a tag.",
        object(vec![
            ("id", id_arg("Tag id")),
            ("label", string().describe("New tag label")),
        ]),
        Ann::Update,
        |c, a| async move {
            let body = json!({"id": a.value("id"), "label": a.value("label")});
            c.client
                .put(&format!("/api/v3/tag/{}", a.js("id")), Some(&body))
                .await
        },
    );

    r.tool(
        "delete_tag",
        "Delete a tag. It is removed from every series and provider using it.",
        object(vec![("id", id_arg("Tag id"))]),
        Ann::Delete,
        |c, a| async move {
            c.client
                .delete(&format!("/api/v3/tag/{}", a.js("id")), None)
                .await
        },
    );

    r.tool(
        "list_import_list_exclusions",
        "Page through series excluded from import lists — series that lists will never re-add.",
        object(vec![
            (
                "page",
                number().optional().describe("Page number (default 1)"),
            ),
            (
                "page_size",
                number().optional().describe("Items per page (default 100)"),
            ),
            (
                "sort_key",
                string()
                    .optional()
                    .describe("Field to sort by, e.g. 'title'"),
            ),
            ("sort_direction", sort_direction()),
        ]),
        Ann::Read,
        |c, a| async move {
            let page_size = a.get("page_size").cloned().unwrap_or(json!(100));
            let qs = Qs::new()
                .add("page", a.get("page"))
                .add("pageSize", Some(&page_size))
                .add("sortKey", a.get("sort_key"))
                .add("sortDirection", a.get("sort_direction"))
                .build();
            c.client
                .get(&format!("/api/v3/importlistexclusion/paged{qs}"))
                .await
        },
    );

    r.tool(
        "add_import_list_exclusion",
        "Exclude a series from import lists by TVDB id, so lists stop re-adding it.",
        object(vec![
            (
                "tvdb_id",
                number().describe("TVDB id of the series to exclude"),
            ),
            (
                "title",
                string().describe("Series title, for display in the Sonarr UI"),
            ),
        ]),
        Ann::Write,
        |c, a| async move {
            let body = json!({"tvdbId": a.value("tvdb_id"), "title": a.value("title")});
            c.client
                .post("/api/v3/importlistexclusion", Some(&body))
                .await
        },
    );

    r.tool(
        "delete_import_list_exclusion",
        "Remove an import list exclusion so lists may add the series again.",
        object(vec![("id", id_arg("Import list exclusion id"))]),
        Ann::Delete,
        |c, a| async move {
            c.client
                .delete(&format!("/api/v3/importlistexclusion/{}", a.js("id")), None)
                .await
        },
    );

    r.tool(
        "list_remote_path_mappings",
        "List remote path mappings — how paths reported by a download client on another host translate to paths Sonarr can read.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/remotepathmapping").await?;
            with_count(&data, "mappings")
        },
    );

    r.tool(
        "add_remote_path_mapping",
        "Add a remote path mapping for a download client host.",
        object(vec![
            (
                "host",
                string().describe("Download client host as configured in Sonarr"),
            ),
            (
                "remote_path",
                string().describe("Path as the download client reports it"),
            ),
            (
                "local_path",
                string().describe("Matching path as Sonarr sees it"),
            ),
        ]),
        Ann::Write,
        |c, a| async move {
            let body = json!({
                "host": a.value("host"),
                "remotePath": a.value("remote_path"),
                "localPath": a.value("local_path"),
            });
            c.client
                .post("/api/v3/remotepathmapping", Some(&body))
                .await
        },
    );

    r.tool(
        "delete_remote_path_mapping",
        "Delete a remote path mapping.",
        object(vec![("id", id_arg("Remote path mapping id"))]),
        Ann::Delete,
        |c, a| async move {
            c.client
                .delete(&format!("/api/v3/remotepathmapping/{}", a.js("id")), None)
                .await
        },
    );
}
