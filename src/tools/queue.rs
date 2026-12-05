use crate::prelude::*;
use crate::tools::shared::*;

fn removal_qs(a: &Args) -> String {
    Qs::new()
        .set(
            "removeFromClient",
            a.get("remove_from_client").cloned().unwrap_or(json!(false)),
        )
        .set(
            "blocklist",
            a.get("blocklist").cloned().unwrap_or(json!(false)),
        )
        .set(
            "skipRedownload",
            a.get("skip_redownload").cloned().unwrap_or(json!(false)),
        )
        .add("changeCategory", a.get("change_category"))
        .build()
}

pub fn register(r: &mut Registry) {
    r.tool(
        "get_queue",
        "List the download queue — everything Sonarr is currently downloading or waiting to import, with progress, status and any error messages.",
        object(vec![
            ("page", number().optional().describe("Page number (default 1)")),
            ("page_size", number().optional().describe("Items per page (default 10 on the Sonarr side)")),
            ("sort_key", string().optional().describe("Field to sort by, e.g. 'timeleft', 'progress'")),
            ("sort_direction", sort_direction()),
            ("series_ids", array(number()).optional().describe("Only items for these series ids")),
            ("protocol", string_enum(&["unknown", "usenet", "torrent"]).optional().describe("Filter by protocol")),
            ("status", array(string()).optional().describe("Filter by queue status, e.g. ['downloading', 'completed', 'warning']")),
            ("include_unknown_series_items", boolean().optional().describe("Include downloads Sonarr could not map to a series")),
            ("include_series", boolean().optional().describe("Include the parent series object")),
            ("include_episode", boolean().optional().describe("Include the episode object")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("page", a.get("page"))
                .add("pageSize", a.get("page_size"))
                .add("sortKey", a.get("sort_key"))
                .add("sortDirection", a.get("sort_direction"))
                .add("seriesIds", a.get("series_ids"))
                .add("protocol", a.get("protocol"))
                .add("status", a.get("status"))
                .add("includeUnknownSeriesItems", a.get("include_unknown_series_items"))
                .add("includeSeries", a.get("include_series"))
                .add("includeEpisode", a.get("include_episode"))
                .build();
            c.client.get(&format!("/api/v3/queue{qs}")).await
        },
    );

    r.tool(
        "get_queue_details",
        "Get the full, unpaged queue with per-episode detail. Useful for finding the queue item id of a specific episode.",
        object(vec![
            ("series_id", number().optional().describe("Only items for this series id")),
            ("episode_ids", array(number()).optional().describe("Only items for these episode ids")),
            ("include_series", boolean().optional().describe("Include the parent series object")),
            ("include_episode", boolean().optional().describe("Include the episode object")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("seriesId", a.get("series_id"))
                .add("episodeIds", a.get("episode_ids"))
                .add("includeSeries", a.get("include_series"))
                .add("includeEpisode", a.get("include_episode"))
                .build();
            let data = c.client.get(&format!("/api/v3/queue/details{qs}")).await?;
            with_count(&data, "items")
        },
    );

    r.tool(
        "get_queue_status",
        "Get queue counts by state — total, errors, warnings and how many items need manual interaction.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move { c.client.get("/api/v3/queue/status").await },
    );

    r.tool(
        "remove_queue_item",
        "Remove one item from the queue. The download stays in the download client unless remove_from_client is true; optionally blocklist the release so it is not grabbed again.",
        object(vec![
            ("id", id_arg("Queue item id")),
            ("remove_from_client", boolean().optional().describe("Also remove the download and its data from the download client (default false)")),
            ("blocklist", boolean().optional().describe("Blocklist the release so Sonarr does not grab it again (default false)")),
            ("skip_redownload", boolean().optional().describe("Do not immediately search for a replacement (default false)")),
            ("change_category", boolean().optional().describe("Move the download to the post-import category instead of deleting it")),
        ]),
        Ann::Delete,
        |c, a| async move {
            let qs = removal_qs(&a);
            c.client
                .delete(&format!("/api/v3/queue/{}{qs}", a.js("id")), None)
                .await
        },
    );

    r.tool(
        "remove_queue_items",
        "Remove several queue items at once, with the same options and defaults as remove_queue_item.",
        object(vec![
            ("ids", array(id_arg_item()).describe("Queue item ids")),
            ("remove_from_client", boolean().optional().describe("Also remove from the download client (default false)")),
            ("blocklist", boolean().optional().describe("Blocklist the releases")),
            ("skip_redownload", boolean().optional().describe("Do not search for replacements")),
            ("change_category", boolean().optional().describe("Move to the post-import category")),
        ]),
        Ann::Delete,
        |c, a| async move {
            let qs = removal_qs(&a);
            let body = json!({"ids": a.value("ids")});
            c.client
                .delete(&format!("/api/v3/queue/bulk{qs}"), Some(&body))
                .await
        },
    );

    r.tool(
        "grab_queue_item",
        "Force Sonarr to import a queue item that is stuck pending or waiting on manual interaction.",
        object(vec![("id", id_arg("Queue item id"))]),
        Ann::Write,
        |c, a| async move {
            c.client
                .post(&format!("/api/v3/queue/grab/{}", a.js("id")), None)
                .await
        },
    );

    r.tool(
        "grab_queue_items",
        "Force import of several stuck queue items at once.",
        object(vec![(
            "ids",
            array(id_arg_item()).describe("Queue item ids"),
        )]),
        Ann::Write,
        |c, a| async move {
            let body = json!({"ids": a.value("ids")});
            c.client.post("/api/v3/queue/grab/bulk", Some(&body)).await
        },
    );
}
