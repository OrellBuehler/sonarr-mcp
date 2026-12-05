use crate::prelude::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "get_calendar",
        "List episodes airing in a date range — what aired recently and what is coming up. Defaults to today and tomorrow on the Sonarr side.",
        object(vec![
            ("start", string().optional().describe("ISO 8601 start date, e.g. '2026-09-01'")),
            ("end", string().optional().describe("ISO 8601 end date, e.g. '2026-09-08'")),
            ("unmonitored", boolean().optional().describe("Include unmonitored episodes (default false on the Sonarr side)")),
            ("include_series", boolean().optional().describe("Include the parent series object; the summary shows seriesTitle either way")),
            ("include_episode_file", boolean().optional().describe("Include the episode file object")),
            ("tags", array(number()).optional().describe("Only series carrying these tag ids")),
            ("detailed", boolean().optional().describe("Return full episode objects instead of summaries")),
        ]),
        Ann::Read,
        |c, a| async move {
            let include_series = a.get("include_series").cloned().unwrap_or(json!(true));
            let tags = a.get("tags").map(|t| Value::String(to_js_string(t)));
            let qs = Qs::new()
                .add("start", a.get("start"))
                .add("end", a.get("end"))
                .add("unmonitored", a.get("unmonitored"))
                .set("includeSeries", include_series)
                .add("includeEpisodeFile", a.get("include_episode_file"))
                .add("tags", tags.as_ref())
                .build();
            let rows = c.client.get(&format!("/api/v3/calendar{qs}")).await?;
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
}
