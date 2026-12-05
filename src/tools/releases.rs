use crate::prelude::*;
use crate::tools::shared::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "search_releases",
        "Run an interactive indexer search and return the releases found, with quality, size, seeders, custom format score and any rejection reasons. Pass the guid and indexerId of the one you want to grab_release. This can take a while — indexers are queried live.",
        object(vec![
            ("episode_id", number().optional().describe("Search for a single episode")),
            ("series_id", number().optional().describe("Series id; combine with season_number")),
            ("season_number", number().optional().describe("Season number to search for; requires series_id")),
            ("include_rejected", boolean().optional().describe("Include releases Sonarr rejected (default true)")),
            ("detailed", boolean().optional().describe("Return full release objects instead of summaries")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("episodeId", a.get("episode_id"))
                .add("seriesId", a.get("series_id"))
                .add("seasonNumber", a.get("season_number"))
                .build();
            let mut rows = c.client.get(&format!("/api/v3/release{qs}")).await?;
            if a.bool("include_rejected") == Some(false) {
                rows = filter_rows(&rows, "rows", |r| {
                    Ok(!read(r, "rejected")?.is_some_and(truthy))
                })?;
            }
            let count = length(&rows)?;
            let releases = if a.bool("detailed") == Some(true) {
                rows
            } else {
                Value::Array(map_all(&rows, "rows", summarize_release)?)
            };
            let mut out = Map::new();
            if let Some(n) = count {
                out.insert("count".into(), n);
            }
            out.insert("releases".into(), releases);
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "grab_release",
        "Send a release from search_releases to the download client.",
        object(vec![
            (
                "guid",
                string().describe("Release guid from search_releases"),
            ),
            (
                "indexer_id",
                number().describe("indexerId of the release from search_releases"),
            ),
        ]),
        Ann::Write,
        |c, a| async move {
            let body = json!({"guid": a.value("guid"), "indexerId": a.value("indexer_id")});
            c.client.post("/api/v3/release", Some(&body)).await
        },
    );

    r.tool(
        "get_manual_import_candidates",
        "List files in a folder or a stuck download with the series and episodes Sonarr would map them to, plus any rejection reasons. Use this to diagnose imports that need manual interaction.",
        object(vec![
            ("folder", string().optional().describe("Absolute path of a folder to inspect")),
            ("download_id", string().optional().describe("Download client id of a stuck download")),
            ("series_id", number().optional().describe("Force mapping to this series id")),
            ("season_number", number().optional().describe("Force mapping to this season number")),
            ("filter_existing_files", boolean().optional().describe("Hide files that are already in the library (default true)")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("folder", a.get("folder"))
                .add("downloadId", a.get("download_id"))
                .add("seriesId", a.get("series_id"))
                .add("seasonNumber", a.get("season_number"))
                .add("filterExistingFiles", a.get("filter_existing_files"))
                .build();
            let data = c.client.get(&format!("/api/v3/manualimport{qs}")).await?;
            with_count(&data, "items")
        },
    );

    r.tool(
        "get_rename_preview",
        "Preview which existing files would be renamed under the current naming configuration, showing the old and new paths. Run the RenameFiles command to apply.",
        object(vec![
            ("series_id", id_arg("Sonarr series id")),
            ("season_number", number().optional().describe("Only this season number")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("seriesId", a.get("series_id"))
                .add("seasonNumber", a.get("season_number"))
                .build();
            let data = c.client.get(&format!("/api/v3/rename{qs}")).await?;
            with_count(&data, "files")
        },
    );

    r.tool(
        "parse_release_title",
        "Parse a release title or file path the way Sonarr does, showing the series, season and episodes it maps to and the detected quality.",
        object(vec![
            ("title", string().optional().describe("Release title to parse")),
            ("path", string().optional().describe("File path to parse instead of a title")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("title", a.get("title"))
                .add("path", a.get("path"))
                .build();
            c.client.get(&format!("/api/v3/parse{qs}")).await
        },
    );
}
