use crate::prelude::*;
use crate::tools::shared::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "get_blocklist",
        "Page through blocklisted releases — releases Sonarr has been told never to grab again, with the reason they were blocked.",
        object(vec![
            ("page", number().optional().describe("Page number (default 1)")),
            ("page_size", number().optional().describe("Items per page (default 10 on the Sonarr side)")),
            ("sort_key", string().optional().describe("Field to sort by, e.g. 'date'")),
            ("sort_direction", sort_direction()),
            ("series_ids", array(number()).optional().describe("Only entries for these series ids")),
            ("protocols", array(string_enum(&["unknown", "usenet", "torrent"])).optional().describe("Only these download protocols")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("page", a.get("page"))
                .add("pageSize", a.get("page_size"))
                .add("sortKey", a.get("sort_key"))
                .add("sortDirection", a.get("sort_direction"))
                .add("seriesIds", a.get("series_ids"))
                .add("protocols", a.get("protocols"))
                .build();
            c.client.get(&format!("/api/v3/blocklist{qs}")).await
        },
    );

    r.tool(
        "remove_blocklist_item",
        "Remove one release from the blocklist so Sonarr may grab it again.",
        object(vec![("id", id_arg("Blocklist entry id"))]),
        Ann::Delete,
        |c, a| async move {
            c.client
                .delete(&format!("/api/v3/blocklist/{}", a.js("id")), None)
                .await
        },
    );

    r.tool(
        "remove_blocklist_items",
        "Remove several releases from the blocklist at once.",
        object(vec![("ids", numbers("Blocklist entry ids"))]),
        Ann::Delete,
        |c, a| async move {
            let body = json!({"ids": a.value("ids")});
            c.client.delete("/api/v3/blocklist/bulk", Some(&body)).await
        },
    );
}
