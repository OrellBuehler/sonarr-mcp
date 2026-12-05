use crate::prelude::*;
use crate::tools::shared::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "get_missing_episodes",
        "Page through monitored episodes that have already aired but have no file — the wanted/missing list.",
        object(vec![
            ("page", number().optional().describe("Page number (default 1)")),
            ("page_size", number().optional().describe("Items per page (default 10 on the Sonarr side)")),
            ("sort_key", string().optional().describe("Field to sort by, e.g. 'airDateUtc'")),
            ("sort_direction", sort_direction()),
            ("monitored", boolean().optional().describe("Only monitored episodes (default true on the Sonarr side)")),
            ("include_series", boolean().optional().describe("Include the parent series object")),
            ("detailed", boolean().optional().describe("Return full episode objects instead of summaries")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("page", a.get("page"))
                .add("pageSize", a.get("page_size"))
                .add("sortKey", a.get("sort_key"))
                .add("sortDirection", a.get("sort_direction"))
                .add("monitored", a.get("monitored"))
                .set(
                    "includeSeries",
                    a.get("include_series").cloned().unwrap_or(json!(true)),
                )
                .build();
            let data = c.client.get(&format!("/api/v3/wanted/missing{qs}")).await?;
            summarize_list(&data, summarize_episode, a.bool("detailed") == Some(true))
        },
    );

    r.tool(
        "get_cutoff_unmet_episodes",
        "Page through episodes that have a file but have not reached their quality profile cutoff — candidates for an upgrade.",
        object(vec![
            ("page", number().optional().describe("Page number (default 1)")),
            ("page_size", number().optional().describe("Items per page (default 10 on the Sonarr side)")),
            ("sort_key", string().optional().describe("Field to sort by, e.g. 'airDateUtc'")),
            ("sort_direction", sort_direction()),
            ("monitored", boolean().optional().describe("Only monitored episodes")),
            ("include_series", boolean().optional().describe("Include the parent series object")),
            ("include_episode_file", boolean().optional().describe("Include the current episode file")),
            ("detailed", boolean().optional().describe("Return full episode objects instead of summaries")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("page", a.get("page"))
                .add("pageSize", a.get("page_size"))
                .add("sortKey", a.get("sort_key"))
                .add("sortDirection", a.get("sort_direction"))
                .add("monitored", a.get("monitored"))
                .set(
                    "includeSeries",
                    a.get("include_series").cloned().unwrap_or(json!(true)),
                )
                .add("includeEpisodeFile", a.get("include_episode_file"))
                .build();
            let data = c.client.get(&format!("/api/v3/wanted/cutoff{qs}")).await?;
            summarize_list(&data, summarize_episode, a.bool("detailed") == Some(true))
        },
    );
}
