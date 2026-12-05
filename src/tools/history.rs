use crate::prelude::*;
use crate::tools::shared::*;

const EVENT_TYPES: [&str; 8] = [
    "unknown",
    "grabbed",
    "seriesFolderImported",
    "downloadFolderImported",
    "downloadFailed",
    "episodeFileDeleted",
    "episodeFileRenamed",
    "downloadIgnored",
];

fn event_type() -> S {
    string_enum(&EVENT_TYPES)
}

pub fn register(r: &mut Registry) {
    r.tool(
        "get_history",
        "Page through the grab and import history — what was grabbed, imported, failed, deleted or renamed, and from which indexer.",
        object(vec![
            ("page", number().optional().describe("Page number (default 1)")),
            ("page_size", number().optional().describe("Items per page (default 10 on the Sonarr side)")),
            ("sort_key", string().optional().describe("Field to sort by, e.g. 'date'")),
            ("sort_direction", sort_direction()),
            ("event_type", array(event_type()).optional().describe("Only these event types")),
            ("episode_id", number().optional().describe("Only history for this episode id")),
            ("series_ids", array(number()).optional().describe("Only history for these series ids")),
            ("download_id", string().optional().describe("Only history for this download client id")),
            ("include_series", boolean().optional().describe("Include the parent series object")),
            ("include_episode", boolean().optional().describe("Include the episode object")),
        ]),
        Ann::Read,
        |c, a| async move {
            let event_ids = a.get("event_type").and_then(Value::as_array).map(|list| {
                Value::Array(
                    list.iter()
                        .map(|t| {
                            let idx = EVENT_TYPES
                                .iter()
                                .position(|e| Some(*e) == t.as_str())
                                .map(|i| i as i64)
                                .unwrap_or(-1);
                            json!(idx)
                        })
                        .collect(),
                )
            });
            let qs = Qs::new()
                .add("page", a.get("page"))
                .add("pageSize", a.get("page_size"))
                .add("sortKey", a.get("sort_key"))
                .add("sortDirection", a.get("sort_direction"))
                .add("eventType", event_ids.as_ref())
                .add("episodeId", a.get("episode_id"))
                .add("seriesIds", a.get("series_ids"))
                .add("downloadId", a.get("download_id"))
                .add("includeSeries", a.get("include_series"))
                .add("includeEpisode", a.get("include_episode"))
                .build();
            c.client.get(&format!("/api/v3/history{qs}")).await
        },
    );

    r.tool(
        "get_history_since",
        "Get every history record since a date, unpaged. Useful for 'what happened since yesterday' style questions.",
        object(vec![
            ("date", string().describe("ISO 8601 date or timestamp, e.g. '2026-09-01'")),
            ("event_type", event_type().optional().describe("Only this event type")),
            ("include_series", boolean().optional().describe("Include the parent series object")),
            ("include_episode", boolean().optional().describe("Include the episode object")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("date", a.get("date"))
                .add("eventType", a.get("event_type"))
                .add("includeSeries", a.get("include_series"))
                .add("includeEpisode", a.get("include_episode"))
                .build();
            let data = c.client.get(&format!("/api/v3/history/since{qs}")).await?;
            with_count(&data, "records")
        },
    );

    r.tool(
        "get_series_history",
        "Get the full history for one series, optionally narrowed to a single season.",
        object(vec![
            ("series_id", id_arg("Sonarr series id")),
            (
                "season_number",
                number().optional().describe("Only this season number"),
            ),
            (
                "event_type",
                event_type().optional().describe("Only this event type"),
            ),
            (
                "include_series",
                boolean()
                    .optional()
                    .describe("Include the parent series object"),
            ),
            (
                "include_episode",
                boolean().optional().describe("Include the episode object"),
            ),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("seriesId", a.get("series_id"))
                .add("seasonNumber", a.get("season_number"))
                .add("eventType", a.get("event_type"))
                .add("includeSeries", a.get("include_series"))
                .add("includeEpisode", a.get("include_episode"))
                .build();
            let data = c.client.get(&format!("/api/v3/history/series{qs}")).await?;
            with_count(&data, "records")
        },
    );

    r.tool(
        "mark_history_item_failed",
        "Mark a grabbed history item as failed. Sonarr blocklists the release and searches for a replacement.",
        object(vec![("id", id_arg("History record id"))]),
        Ann::Destructive,
        |c, a| async move {
            c.client
                .post(&format!("/api/v3/history/failed/{}", a.js("id")), None)
                .await
        },
    );
}
