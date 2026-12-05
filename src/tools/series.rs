use crate::prelude::*;
use crate::tools::shared::*;

const MONITOR_TYPES: [&str; 14] = [
    "unknown",
    "all",
    "future",
    "missing",
    "existing",
    "firstSeason",
    "lastSeason",
    "latestSeason",
    "pilot",
    "recent",
    "monitorSpecials",
    "unmonitorSpecials",
    "none",
    "skip",
];

const SERIES_TYPES: [&str; 3] = ["standard", "daily", "anime"];

pub fn register(r: &mut Registry) {
    r.tool(
        "list_series",
        "List all series in the Sonarr library as compact summaries (id, title, year, status, monitored, quality profile, path, statistics). Use get_series for the full object with seasons, images and alternate titles.",
        object(vec![
            ("search", string().optional().describe("Case-insensitive substring matched against the series title")),
            ("monitored", boolean().optional().describe("Only monitored (true) or unmonitored (false)")),
            ("tvdb_id", number().optional().describe("Look up a single series by its TVDB id")),
            ("detailed", boolean().optional().describe("Return the full series objects instead of summaries (large payload)")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new().add("tvdbId", a.get("tvdb_id")).build();
            let mut rows = c.client.get(&format!("/api/v3/series{qs}")).await?;
            if let Some(search) = a.str("search").filter(|s| !s.is_empty()) {
                let q = search.to_lowercase();
                rows = filter_rows(&rows, "rows", |s| {
                    let title = match read(s, "title")? {
                        None | Some(Value::Null) => String::new(),
                        Some(t) => to_js_string(t),
                    };
                    Ok(title.to_lowercase().contains(&q))
                })?;
            }
            if let Some(monitored) = a.bool("monitored") {
                rows = filter_rows(&rows, "rows", |s| {
                    Ok(read(s, "monitored")? == Some(&Value::Bool(monitored)))
                })?;
            }
            let count = length(&rows)?;
            let series = if a.bool("detailed") == Some(true) {
                rows
            } else {
                Value::Array(map_all(&rows, "rows", summarize_series)?)
            };
            let mut out = Map::new();
            if let Some(n) = count {
                out.insert("count".into(), n);
            }
            out.insert("series".into(), series);
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_series",
        "Get the full series object for one series, including seasons with their per-season statistics and monitored flags.",
        object(vec![
            ("id", id_arg("Sonarr series id (not the TVDB id)")),
            ("include_season_images", boolean().optional().describe("Include per-season image URLs")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("includeSeasonImages", a.get("include_season_images"))
                .build();
            c.client
                .get(&format!("/api/v3/series/{}{qs}", a.js("id")))
                .await
        },
    );

    r.tool(
        "lookup_series",
        "Search TVDB for series to add, by title or by an id term such as 'tvdb:121361' or 'imdb:tt0944947'. Returns candidates with tvdbId, title, year and overview — pass the tvdbId to add_series.",
        object(vec![("term", string().describe("Search term, e.g. 'Breaking Bad' or 'tvdb:81189'"))]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new().add("term", a.get("term")).build();
            let data = c.client.get(&format!("/api/v3/series/lookup{qs}")).await?;
            let count = length(&data)?;
            let mut results = Vec::new();
            for s in items(&data, "data", "map")? {
                read(s, "title")?;
                let g = |k: &str| prop(s, k).cloned();
                let season_count = match prop(s, "seasons") {
                    None | Some(Value::Null) => None,
                    Some(v) => length(v)?,
                };
                let already = prop(s, "id").filter(|v| truthy(v)).cloned();
                results.push(Value::Object(prune(vec![
                    ("title", g("title")),
                    ("year", g("year")),
                    ("tvdbId", g("tvdbId")),
                    ("imdbId", g("imdbId")),
                    ("status", g("status")),
                    ("network", g("network")),
                    ("seriesType", g("seriesType")),
                    ("runtime", g("runtime")),
                    ("overview", g("overview")),
                    ("seasonCount", season_count),
                    ("alreadyAdded", already),
                ])));
            }
            let mut out = Map::new();
            if let Some(n) = count {
                out.insert("count".into(), n);
            }
            out.insert("results".into(), Value::Array(results));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "add_series",
        "Add a new series to the library by TVDB id. Resolves the series metadata via lookup, then posts it with the given root folder and quality profile. Use list_root_folders and list_quality_profiles first to get valid ids.",
        object(vec![
            ("tvdb_id", number().describe("TVDB id of the series, from lookup_series")),
            ("quality_profile_id", number().describe("Quality profile id, from list_quality_profiles")),
            ("root_folder_path", string().describe("Root folder path, from list_root_folders")),
            ("monitored", boolean().optional().describe("Monitor the series (default true)")),
            ("monitor", string_enum(&MONITOR_TYPES).optional().describe("Which episodes to monitor when adding (default 'all')")),
            ("season_folder", boolean().optional().describe("Use season folders (default true)")),
            ("series_type", string_enum(&SERIES_TYPES).optional().describe("Series type (default 'standard')")),
            ("search_for_missing_episodes", boolean().optional().describe("Start a search for missing episodes right after adding (default false)")),
            ("search_for_cutoff_unmet_episodes", boolean().optional().describe("Start a search for cutoff unmet episodes right after adding")),
            ("tags", array(number()).optional().describe("Tag ids to apply, from list_tags")),
        ]),
        Ann::Write,
        |c, a| async move {
            let tvdb = a.value("tvdb_id");
            let term = format!("tvdb:{}", to_js_string(&tvdb));
            let qs = Qs::new().set("term", term).build();
            let found = c
                .client
                .get(&format!("/api/v3/series/lookup{qs}"))
                .await?;
            let mut matched = None;
            for s in items(&found, "found", "find")? {
                if strict_equal(read(s, "tvdbId")?, Some(&tvdb)) {
                    matched = Some(s.clone());
                    break;
                }
            }
            let matched = matched.or_else(|| items(&found, "found", "find").ok()?.first().cloned());
            let matched = match matched {
                Some(m) if truthy(&m) => m,
                _ => {
                    return Err(Error::new(format!(
                        "No series found on TVDB for tvdbId {}",
                        to_js_string(&tvdb)
                    )))
                }
            };
            let mut body = spread(&matched);
            body.insert("qualityProfileId".into(), a.value("quality_profile_id"));
            body.insert("rootFolderPath".into(), a.value("root_folder_path"));
            body.insert("monitored".into(), a.get("monitored").cloned().unwrap_or(json!(true)));
            body.insert("seasonFolder".into(), a.get("season_folder").cloned().unwrap_or(json!(true)));
            if let Some(t) = a.get("series_type") {
                body.insert("seriesType".into(), t.clone());
            }
            if let Some(t) = a.get("tags") {
                body.insert("tags".into(), t.clone());
            }
            body.insert(
                "addOptions".into(),
                json!({
                    "monitor": a.get("monitor").cloned().unwrap_or(json!("all")),
                    "searchForMissingEpisodes": a.get("search_for_missing_episodes").cloned().unwrap_or(json!(false)),
                    "searchForCutoffUnmetEpisodes": a.get("search_for_cutoff_unmet_episodes").cloned().unwrap_or(json!(false)),
                }),
            );
            let res = c
                .client
                .post("/api/v3/series", Some(&Value::Object(body)))
                .await?;
            summarize_series(&res)
        },
    );

    r.tool(
        "update_series",
        "Update settings on an existing series. Fetches the current series, merges the given fields and puts it back — only the fields you pass are changed.",
        object(vec![
            ("id", id_arg("Sonarr series id")),
            ("monitored", boolean().optional().describe("Monitor or unmonitor the series")),
            ("quality_profile_id", number().optional().describe("New quality profile id")),
            ("series_type", string_enum(&SERIES_TYPES).optional().describe("New series type")),
            ("season_folder", boolean().optional().describe("Use season folders")),
            ("monitor_new_items", string_enum(&["all", "none"]).optional().describe("Whether newly added seasons are monitored")),
            ("root_folder_path", string().optional().describe("New root folder path")),
            ("path", string().optional().describe("New series folder path")),
            ("tags", array(number()).optional().describe("Replace the tag ids on this series")),
            ("move_files", boolean().optional().describe("Move existing files when the path or root folder changes (default false)")),
        ]),
        Ann::Update,
        |c, a| async move {
            let id = a.js("id");
            let current = c.client.get(&format!("/api/v3/series/{id}")).await?;
            let mut body = spread(&current);
            for (key, arg) in [
                ("monitored", "monitored"),
                ("qualityProfileId", "quality_profile_id"),
                ("seriesType", "series_type"),
                ("seasonFolder", "season_folder"),
                ("monitorNewItems", "monitor_new_items"),
                ("rootFolderPath", "root_folder_path"),
                ("path", "path"),
                ("tags", "tags"),
            ] {
                if let Some(v) = a.get(arg) {
                    body.insert(key.into(), v.clone());
                }
            }
            let qs = Qs::new().add("moveFiles", a.get("move_files")).build();
            let res = c
                .client
                .put(&format!("/api/v3/series/{id}{qs}"), Some(&Value::Object(body)))
                .await?;
            summarize_series(&res)
        },
    );

    r.tool(
        "delete_series",
        "Remove a series from the library. Optionally delete its files from disk and add an import list exclusion so lists do not re-add it.",
        object(vec![
            ("id", id_arg("Sonarr series id")),
            ("delete_files", boolean().optional().describe("Also delete the series folder and files from disk (default false)")),
            ("add_import_list_exclusion", boolean().optional().describe("Add an import list exclusion for this series (default false)")),
        ]),
        Ann::Delete,
        |c, a| async move {
            let qs = Qs::new()
                .add("deleteFiles", a.get("delete_files"))
                .add("addImportListExclusion", a.get("add_import_list_exclusion"))
                .build();
            c.client
                .delete(&format!("/api/v3/series/{}{qs}", a.js("id")), None)
                .await
        },
    );

    r.tool(
        "edit_series_bulk",
        "Apply the same change to many series at once (the series editor): monitoring, quality profile, series type, season folders, root folder or tags.",
        object(vec![
            ("series_ids", numbers("Sonarr series ids to edit")),
            ("monitored", boolean().optional().describe("Monitor or unmonitor all of them")),
            ("quality_profile_id", number().optional().describe("Quality profile id to set")),
            ("series_type", string_enum(&SERIES_TYPES).optional().describe("Series type to set")),
            ("season_folder", boolean().optional().describe("Use season folders")),
            ("monitor_new_items", string_enum(&["all", "none"]).optional().describe("Monitoring for new seasons")),
            ("root_folder_path", string().optional().describe("Move all of them to this root folder")),
            ("tags", array(number()).optional().describe("Tag ids to add, remove or replace")),
            ("apply_tags", string_enum(&["add", "remove", "replace"]).optional().describe("How to apply 'tags' (default 'add')")),
            ("move_files", boolean().optional().describe("Move files when changing the root folder (default false)")),
        ]),
        Ann::Update,
        |c, a| async move {
            let cl = |k: &str| a.get(k).cloned();
            let apply = a.get("tags").map(|_| cl("apply_tags").unwrap_or(json!("add")));
            let body = Value::Object(prune(vec![
                ("seriesIds", cl("series_ids")),
                ("monitored", cl("monitored")),
                ("qualityProfileId", cl("quality_profile_id")),
                ("seriesType", cl("series_type")),
                ("seasonFolder", cl("season_folder")),
                ("monitorNewItems", cl("monitor_new_items")),
                ("rootFolderPath", cl("root_folder_path")),
                ("tags", cl("tags")),
                ("applyTags", apply),
                ("moveFiles", cl("move_files")),
            ]));
            let res = c.client.put("/api/v3/series/editor", Some(&body)).await?;
            let count = length(&res)?;
            let series = Value::Array(map_all(&res, "res", summarize_series)?);
            let mut out = Map::new();
            if let Some(n) = count {
                out.insert("count".into(), n);
            }
            out.insert("series".into(), series);
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "delete_series_bulk",
        "Remove many series from the library at once, optionally deleting their files and adding import list exclusions.",
        object(vec![
            ("series_ids", numbers("Sonarr series ids to delete")),
            ("delete_files", boolean().optional().describe("Also delete files from disk (default false)")),
            ("add_import_list_exclusion", boolean().optional().describe("Add import list exclusions (default false)")),
        ]),
        Ann::Delete,
        |c, a| async move {
            let body = json!({
                "seriesIds": a.value("series_ids"),
                "deleteFiles": a.get("delete_files").cloned().unwrap_or(json!(false)),
                "addImportListExclusion": a.get("add_import_list_exclusion").cloned().unwrap_or(json!(false)),
            });
            c.client.delete("/api/v3/series/editor", Some(&body)).await
        },
    );

    r.tool(
        "get_series_folder",
        "Get the folder path Sonarr would use for a series, given the current naming configuration.",
        object(vec![("id", id_arg("Sonarr series id"))]),
        Ann::Read,
        |c, a| async move {
            c.client
                .get(&format!("/api/v3/series/{}/folder", a.js("id")))
                .await
        },
    );

    r.tool(
        "set_season_monitored",
        "Monitor or unmonitor whole seasons of a series. Pass season numbers (0 is specials); omit them to apply to every season.",
        object(vec![
            ("series_id", id_arg("Sonarr series id")),
            ("monitored", boolean().describe("true to monitor, false to unmonitor")),
            ("season_numbers", array(number()).optional().describe("Season numbers to change; all seasons when omitted")),
        ]),
        Ann::Update,
        |c, a| async move {
            let id = a.js("series_id");
            let monitored = a.value("monitored");
            let current = c.client.get(&format!("/api/v3/series/{id}")).await?;
            let seasons_value = match read(&current, "seasons")? {
                None | Some(Value::Null) => Value::Array(Vec::new()),
                Some(v) => v.clone(),
            };
            let wanted = a.get("season_numbers").and_then(Value::as_array);
            let mut seasons = Vec::new();
            for s in items(&seasons_value, "(current.seasons ?? [])", "map")? {
                let hit = match wanted {
                    None => true,
                    Some(list) => {
                        let n = read(s, "seasonNumber")?;
                        list.iter().any(|w| matches!((Some(w), n), (Some(Value::Number(x)), Some(Value::Number(y))) if x.as_f64() == y.as_f64()))
                    }
                };
                if hit {
                    let mut m = spread(s);
                    m.insert("monitored".into(), monitored.clone());
                    seasons.push(Value::Object(m));
                } else {
                    seasons.push(s.clone());
                }
            }
            let mut body = spread(&current);
            body.insert("seasons".into(), Value::Array(seasons));
            let res = c
                .client
                .put(&format!("/api/v3/series/{id}"), Some(&Value::Object(body)))
                .await?;
            let res_id = read(&res, "id")?.cloned();
            let title = read(&res, "title")?.cloned();
            let res_seasons = match read(&res, "seasons")? {
                None | Some(Value::Null) => Value::Array(Vec::new()),
                Some(v) => v.clone(),
            };
            let mut out_seasons = Vec::new();
            for s in items(&res_seasons, "(res.seasons ?? [])", "map")? {
                read(s, "seasonNumber")?;
                out_seasons.push(Value::Object(prune(vec![
                    ("seasonNumber", prop(s, "seasonNumber").cloned()),
                    ("monitored", prop(s, "monitored").cloned()),
                ])));
            }
            Ok(Value::Object(prune(vec![
                ("id", res_id),
                ("title", title),
                ("seasons", Some(Value::Array(out_seasons))),
            ])))
        },
    );
}
