use crate::prelude::*;
use crate::schema::Pattern;
use crate::tools::shared::*;

fn plain_file_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        && !s.chars().all(|c| c == '.')
}

pub fn register(r: &mut Registry) {
    r.tool(
        "get_system_status",
        "Get version, branch, runtime, install source, OS and the paths Sonarr is using. Start here when diagnosing anything.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move { c.client.get("/api/v3/system/status").await },
    );

    r.tool(
        "get_health",
        "Get the active health check warnings and errors, with the wiki link explaining each one.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/health").await?;
            with_count(&data, "issues")
        },
    );

    r.tool(
        "get_disk_space",
        "Get free and total space for every drive and root folder Sonarr can see.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/diskspace").await?;
            with_count(&data, "disks")
        },
    );

    r.tool(
        "get_updates",
        "List available Sonarr updates for the current branch, with changelogs and whether each is installed or installable.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/update").await?;
            with_count(&data, "updates")
        },
    );

    r.tool(
        "list_logs",
        "Page through Sonarr's log entries, newest first by default. Filter by level to find errors quickly.",
        object(vec![
            ("page", number().optional().describe("Page number (default 1)")),
            ("page_size", number().optional().describe("Entries per page (default 10 on the Sonarr side)")),
            ("sort_key", string().optional().describe("Field to sort by, e.g. 'time'")),
            ("sort_direction", sort_direction()),
            ("level", string_enum(&["trace", "debug", "info", "warn", "error", "fatal"]).optional().describe("Only entries at this level")),
        ]),
        Ann::Read,
        |c, a| async move {
            let qs = Qs::new()
                .add("page", a.get("page"))
                .add("pageSize", a.get("page_size"))
                .set("sortKey", a.get("sort_key").cloned().unwrap_or(json!("time")))
                .set(
                    "sortDirection",
                    a.get("sort_direction").cloned().unwrap_or(json!("descending")),
                )
                .add("level", a.get("level"))
                .build();
            c.client.get(&format!("/api/v3/log{qs}")).await
        },
    );

    r.tool(
        "list_log_files",
        "List the log files on disk with their names, sizes and download paths.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/log/file").await?;
            with_count(&data, "files")
        },
    );

    r.tool(
        "get_log_file",
        "Download the contents of one log file as text.",
        object(vec![(
            "filename",
            string()
                .regex(Pattern {
                    source: r"^(?!\.+$)[\w.-]+$",
                    message: "Must be a plain file name",
                    test: plain_file_name,
                })
                .describe("Log file name from list_log_files, e.g. 'sonarr.txt'"),
        )]),
        Ann::Read,
        |c, a| async move {
            let text = c
                .client
                .fetch_text(&format!("/api/v3/log/file/{}", enc(a.req("filename"))))
                .await?;
            Ok(Value::String(text))
        },
    );

    r.tool(
        "list_backups",
        "List the database backups Sonarr has taken, with their type, size and date. Run the Backup command to create a new one.",
        object(vec![]),
        Ann::Read,
        |c, _a| async move {
            let data = c.client.get("/api/v3/system/backup").await?;
            with_count(&data, "backups")
        },
    );

    r.tool(
        "restart_sonarr",
        "Restart the Sonarr application. It is unreachable for a few seconds afterwards.",
        object(vec![]),
        Ann::Destructive,
        |c, _a| async move { c.client.post("/api/v3/system/restart", None).await },
    );
}
