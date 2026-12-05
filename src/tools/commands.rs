use crate::prelude::*;
use crate::tools::shared::*;

pub const COMMANDS: [&str; 20] = [
    "RefreshSeries",
    "RescanSeries",
    "SeriesSearch",
    "SeasonSearch",
    "EpisodeSearch",
    "MissingEpisodeSearch",
    "CutoffUnmetEpisodeSearch",
    "RssSync",
    "RenameFiles",
    "RenameSeries",
    "DownloadedEpisodesScan",
    "ManualImport",
    "RefreshMonitoredDownloads",
    "ProcessMonitoredDownloads",
    "ImportListSync",
    "ClearBlocklist",
    "Housekeeping",
    "MessagingCleanup",
    "CheckHealth",
    "Backup",
];

fn summarize_command(c: &Value) -> Result<Value> {
    read(c, "id")?;
    let g = |k: &str| prop(c, k).cloned();
    let name = match prop(c, "commandName") {
        None | Some(Value::Null) => g("name"),
        Some(v) => Some(v.clone()),
    };
    Ok(Value::Object(prune(vec![
        ("id", g("id")),
        ("name", name),
        ("status", g("status")),
        ("queued", g("queued")),
        ("started", g("started")),
        ("ended", g("ended")),
        ("duration", g("duration")),
        ("trigger", g("trigger")),
        ("message", g("message")),
        ("exception", g("exception")),
    ])))
}

async fn queue_command(c: &Ctx, body: Map<String, Value>) -> Result<Value> {
    let res = c
        .client
        .post("/api/v3/command", Some(&Value::Object(body)))
        .await?;
    summarize_command(&res)
}

fn command(name: &str, extra: Vec<(&str, Option<Value>)>) -> Map<String, Value> {
    let mut body = Map::new();
    body.insert("name".into(), json!(name));
    body.extend(prune(extra));
    body
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_commands",
        "List commands Sonarr is currently running or has recently run, with their status and duration.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/command").await?;
            let count = length(&data)?;
            let commands = Value::Array(map_all(&data, "data", summarize_command)?);
            let mut out = Map::new();
            if let Some(n) = count {
                out.insert("count".into(), n);
            }
            out.insert("commands".into(), commands);
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_command",
        "Get the status of a single command by id — poll this after starting a search or refresh.",
        object(vec![(
            "id",
            id_arg("Command id returned when the command was queued"),
        )]),
        Ann::Read,
        |c, a| async move {
            c.client
                .get(&format!("/api/v3/command/{}", a.js("id")))
                .await
        },
    );

    r.tool(
        "run_command",
        format!("Queue a Sonarr command by name. Only library and maintenance commands are allowed: {}. Commands that update the application or reset the API key are not available. Prefer the dedicated tools (refresh_series, search_series, ...) where one exists.", COMMANDS.join(", ")),
        object(vec![
            ("name", string_enum(&COMMANDS).describe("Command name, e.g. 'RssSync'")),
            ("params", record().optional().describe("Extra command body fields, e.g. { seriesId: 12 } or { episodeIds: [1, 2] }; a 'name' key is ignored")),
        ]),
        Ann::Destructive,
        |c, a| async move {
            let mut body = Map::new();
            for (k, v) in a.record("params") {
                if k.to_lowercase() != "name" {
                    body.insert(k, v);
                }
            }
            body.insert("name".into(), a.value("name"));
            queue_command(&c, body).await
        },
    );

    r.tool(
        "cancel_command",
        "Cancel a queued or running command.",
        object(vec![("id", id_arg("Command id"))]),
        Ann::Delete,
        |c, a| async move {
            c.client
                .delete(&format!("/api/v3/command/{}", a.js("id")), None)
                .await
        },
    );

    r.tool(
        "refresh_series",
        "Refresh metadata from TVDB for one series, or for the whole library when no id is given.",
        object(vec![(
            "series_id",
            number()
                .optional()
                .describe("Sonarr series id; all series when omitted"),
        )]),
        Ann::Write,
        |c, a| async move {
            queue_command(
                &c,
                command(
                    "RefreshSeries",
                    vec![("seriesId", a.get("series_id").cloned())],
                ),
            )
            .await
        },
    );

    r.tool(
        "rescan_series",
        "Rescan the folder of one series (or all series) to pick up files added or removed outside Sonarr.",
        object(vec![("series_id", number().optional().describe("Sonarr series id; all series when omitted"))]),
        Ann::Write,
        |c, a| async move {
            queue_command(
                &c,
                command("RescanSeries", vec![("seriesId", a.get("series_id").cloned())]),
            )
            .await
        },
    );

    r.tool(
        "search_series",
        "Start an automatic search for all monitored missing episodes of a series.",
        object(vec![("series_id", id_arg("Sonarr series id"))]),
        Ann::Write,
        |c, a| async move {
            queue_command(
                &c,
                command(
                    "SeriesSearch",
                    vec![("seriesId", a.get("series_id").cloned())],
                ),
            )
            .await
        },
    );

    r.tool(
        "search_season",
        "Start an automatic search for one season of a series.",
        object(vec![
            ("series_id", id_arg("Sonarr series id")),
            (
                "season_number",
                number().describe("Season number (0 is specials)"),
            ),
        ]),
        Ann::Write,
        |c, a| async move {
            queue_command(
                &c,
                command(
                    "SeasonSearch",
                    vec![
                        ("seriesId", a.get("series_id").cloned()),
                        ("seasonNumber", a.get("season_number").cloned()),
                    ],
                ),
            )
            .await
        },
    );

    r.tool(
        "search_episodes",
        "Start an automatic search for specific episodes. Use search_releases first if you want to pick a release by hand.",
        object(vec![("episode_ids", numbers("Sonarr episode ids"))]),
        Ann::Write,
        |c, a| async move {
            queue_command(
                &c,
                command("EpisodeSearch", vec![("episodeIds", a.get("episode_ids").cloned())]),
            )
            .await
        },
    );

    r.tool(
        "list_scheduled_tasks",
        "List Sonarr's scheduled maintenance tasks with their interval and last and next execution times.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/system/task").await?;
            with_count(&data, "tasks")
        },
    );

    r.tool(
        "get_scheduled_task",
        "Get a single scheduled task by id.",
        object(vec![("id", id_arg("Scheduled task id"))]),
        Ann::Read,
        |c, a| async move {
            c.client
                .get(&format!("/api/v3/system/task/{}", a.js("id")))
                .await
        },
    );
}
