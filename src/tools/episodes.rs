use crate::prelude::*;
use crate::tools::shared::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "list_episodes",
        "List episodes as compact summaries (id, season/episode number, title, air date, hasFile, monitored). Filter by series, season or episode file. Use get_episode for the full object.",
        object(vec![
            ("series_id", number().optional().describe("Only episodes of this Sonarr series id")),
            ("season_number", number().optional().describe("Only this season number (0 is specials); requires series_id")),
            ("episode_ids", array(number()).optional().describe("Fetch these specific episode ids")),
            ("episode_file_id", number().optional().describe("Only episodes linked to this episode file id")),
            ("include_series", boolean().optional().describe("Include the parent series object")),
            ("include_episode_file", boolean().optional().describe("Include the episode file object")),
            ("missing_only", boolean().optional().describe("Only episodes without a file (hasFile false)")),
            ("monitored", boolean().optional().describe("Only monitored (true) or unmonitored (false)")),
            ("detailed", boolean().optional().describe("Return full episode objects instead of summaries")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("seriesId", a.get("series_id"))
                .add("seasonNumber", a.get("season_number"))
                .add("episodeIds", a.get("episode_ids"))
                .add("episodeFileId", a.get("episode_file_id"))
                .add("includeSeries", a.get("include_series"))
                .add("includeEpisodeFile", a.get("include_episode_file"))
                .build();
            let mut rows = c.client.get(&format!("/api/v3/episode{qs}")).await?;
            if a.bool("missing_only") == Some(true) {
                rows = filter_rows(&rows, "rows", |e| {
                    Ok(!read(e, "hasFile")?.is_some_and(truthy))
                })?;
            }
            if let Some(monitored) = a.bool("monitored") {
                rows = filter_rows(&rows, "rows", |e| {
                    Ok(read(e, "monitored")? == Some(&Value::Bool(monitored)))
                })?;
            }
            let count = length(&rows)?;
            let episodes = if a.bool("detailed") == Some(true) {
                rows
            } else {
                Value::Array(map_all(&rows, "rows", summarize_episode)?)
            };
            let mut out = Map::new();
            if let Some(n) = count {
                out.insert("count".into(), n);
            }
            out.insert("episodes".into(), episodes);
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_episode",
        "Get the full episode object, including the overview and the linked episode file with its quality and media info.",
        object(vec![("id", id_arg("Sonarr episode id"))]),
        Ann::Read,
        |c, a| async move {
            c.client
                .get(&format!("/api/v3/episode/{}", a.js("id")))
                .await
        },
    );

    r.tool(
        "set_episodes_monitored",
        "Monitor or unmonitor individual episodes. Use set_season_monitored for whole seasons.",
        object(vec![
            ("episode_ids", numbers("Sonarr episode ids")),
            (
                "monitored",
                boolean().describe("true to monitor, false to unmonitor"),
            ),
        ]),
        Ann::Update,
        |c, a| async move {
            let body =
                json!({"episodeIds": a.value("episode_ids"), "monitored": a.value("monitored")});
            c.client.put("/api/v3/episode/monitor", Some(&body)).await
        },
    );

    r.tool(
        "list_episode_files",
        "List episode files on disk for a series, with path, size, quality, languages and release group.",
        object(vec![
            ("series_id", number().optional().describe("Sonarr series id")),
            ("episode_file_ids", array(number()).optional().describe("Fetch these specific file ids")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("seriesId", a.get("series_id"))
                .add("episodeFileIds", a.get("episode_file_ids"))
                .build();
            let data = c.client.get(&format!("/api/v3/episodefile{qs}")).await?;
            with_count(&data, "files")
        },
    );

    r.tool(
        "get_episode_file",
        "Get a single episode file, including its full media info.",
        object(vec![("id", id_arg("Episode file id"))]),
        Ann::Read,
        |c, a| async move {
            c.client
                .get(&format!("/api/v3/episodefile/{}", a.js("id")))
                .await
        },
    );

    r.tool(
        "delete_episode_file",
        "Delete one episode file from disk. The episode stays in the library and becomes missing.",
        object(vec![("id", id_arg("Episode file id"))]),
        Ann::Delete,
        |c, a| async move {
            c.client
                .delete(&format!("/api/v3/episodefile/{}", a.js("id")), None)
                .await
        },
    );

    r.tool(
        "delete_episode_files",
        "Delete several episode files from disk in one call.",
        object(vec![(
            "episode_file_ids",
            numbers("Episode file ids to delete"),
        )]),
        Ann::Delete,
        |c, a| async move {
            let body = json!({"episodeFileIds": a.value("episode_file_ids")});
            c.client
                .delete("/api/v3/episodefile/bulk", Some(&body))
                .await
        },
    );

    r.tool(
        "update_episode_files",
        "Change the recorded quality, languages, release group or scene name of existing episode files (the file editor). Does not touch the files on disk.",
        object(vec![
            ("episode_file_ids", numbers("Episode file ids to update")),
            ("quality", record().optional().describe("QualityModel object, e.g. { quality: { id: 9 }, revision: { version: 1 } }")),
            ("languages", array(record()).optional().describe("Language objects, e.g. [{ id: 1, name: 'English' }] — see list_languages")),
            ("release_group", string().optional().describe("Release group to record")),
            ("scene_name", string().optional().describe("Scene name to record")),
        ]),
        Ann::Update,
        |c, a| async move {
            let cl = |k: &str| a.get(k).cloned();
            let body = Value::Object(prune(vec![
                ("episodeFileIds", cl("episode_file_ids")),
                ("quality", cl("quality")),
                ("languages", cl("languages")),
                ("releaseGroup", cl("release_group")),
                ("sceneName", cl("scene_name")),
            ]));
            c.client.put("/api/v3/episodefile/editor", Some(&body)).await
        },
    );
}
