# sonarr-mcp

[![npm version](https://img.shields.io/npm/v/@orellbuehler/sonarr-mcp)](https://www.npmjs.com/package/@orellbuehler/sonarr-mcp)
[![CI](https://github.com/OrellBuehler/sonarr-mcp/actions/workflows/ci.yml/badge.svg)](https://github.com/OrellBuehler/sonarr-mcp/actions/workflows/ci.yml)
[![license](https://img.shields.io/npm/l/@orellbuehler/sonarr-mcp)](LICENSE)

Connect AI agents to [Sonarr](https://sonarr.tv/). This [Model Context Protocol](https://modelcontextprotocol.io/) server exposes the Sonarr v3 API as 136 tools, so assistants like Claude can manage your TV library — add series, chase missing episodes, unstick the download queue, tune quality profiles, and diagnose health issues.

Works with any MCP client: Claude Code, Claude Desktop, or your own agent.

## Highlights

- **Library management** — search TVDB, add and remove series, edit them one at a time or in bulk, and monitor or unmonitor whole seasons
- **Episodes and files** — list episodes, find what is missing, delete or re-tag episode files, preview renames
- **Downloads** — inspect the queue, remove or blocklist stuck grabs, force imports, and diagnose files needing manual interaction
- **Interactive search** — query indexers live, see why releases were rejected, and grab the one you want by hand
- **Quality tuning** — quality profiles and definitions, custom formats, release and delay profiles
- **Configuration** — indexers, download clients, import lists, notifications, root folders, tags, naming, and media management
- **Diagnostics** — system status, health checks, disk space, scheduled tasks, command history, and log files
- **Compact by default** — list tools return summaries instead of Sonarr's very large objects, with `detailed: true` when you need everything

Things you can ask once it's connected:

> "What's airing this week, and is anything already missing?"
>
> "Add Severance, 1080p profile, into /tv and search for the whole thing"
>
> "The queue is stuck — what's wrong and can you fix it?"
>
> "Find me a release for the season finale that isn't x265"
>
> "Which of my series are still below their quality cutoff?"

## Why Rust

An MCP client starts its own copy of the server for every session, so what one server process costs is paid once per open session. The server was first written in TypeScript for Node.js and is now a Rust program that builds to a single native binary. There is no JavaScript runtime to start and no `node_modules` to install, so there is less overhead per process.

Measured on the last Node.js release and on the Rust version named in the table:

|                                    | Node.js (0.2.3) | Rust (0.4.0)     |
| ---------------------------------- | --------------- | ---------------- |
| Time to `initialize` answer        | 233 ms          | 6 ms             |
| Resident memory after `tools/list` | 75 MB           | 4 MB             |
| Installed size                     | 29 MB           | 3.4 MB, one file |

The figures come from one machine (Ryzen 7 5800X3D, Linux x64, Node 22.17) and are the median of 5 runs. Time to `initialize` answer is the time from process start to the answer to the MCP `initialize` request. Memory is the resident set size (RSS) after a `tools/list` request. Both versions were started directly, not through `npx`, and the Rust figures are for the code of the version named in the table. Other hardware will give other numbers.

These savings apply when the MCP client runs the binary itself. With `npx`, the npm process and a small Node launcher stay running next to the server for the whole session, and it takes longer to start. For [homeassistant-mcp](https://github.com/OrellBuehler/homeassistant-mcp), a sibling package with the same launcher, the total was about 175 MB resident (npm about 125 MB, launcher about 45 MB, server about 4 MB) and starting took 1 to 2 s. This was not measured for this package.

`npx` is the convenient option: it needs only Node 18 or newer and no Rust toolchain, and `npx -y @orellbuehler/sonarr-mcp@latest` picks up new releases. The binary from `cargo install` or a release download is the lean one: the client runs it directly and no Node process stays behind.

## Install

The server is a single native binary. All three ways below run the same server; they differ in how it is started and updated (see [Why Rust](#why-rust)).

First get your API key from Sonarr: **Settings > General > Security > API Key**. Then register the server with your MCP client using one of the options below and restart the client. The tools are available immediately.

### npx

Needs Node 18 or newer and no Rust toolchain. The npm package [`@orellbuehler/sonarr-mcp`](https://www.npmjs.com/package/@orellbuehler/sonarr-mcp) bundles the binaries for Linux x64 and arm64 (static musl), macOS x64 and arm64, and Windows x64 behind a small Node launcher.

```bash
claude mcp add sonarr \
  --env SONARR_URL=http://your-sonarr-host:8989 \
  --env SONARR_API_KEY=your-api-key \
  -- npx -y @orellbuehler/sonarr-mcp@latest
```

`@latest` makes npx pick up new releases; use `@orellbuehler/sonarr-mcp@X.Y.Z` to stay on one version.

### cargo install

Needs Rust 1.85 or newer. The package is not on crates.io, so install it from GitHub:

```bash
cargo install --git https://github.com/OrellBuehler/sonarr-mcp
```

This builds the current `main` and puts `sonarr-mcp` in `~/.cargo/bin`. Register the binary by its absolute path, because an MCP client may not have that directory on its `PATH`:

```bash
claude mcp add sonarr \
  --env SONARR_URL=http://your-sonarr-host:8989 \
  --env SONARR_API_KEY=your-api-key \
  -- "$HOME/.cargo/bin/sonarr-mcp"
```

To build a release instead of `main`, add `--tag vX.Y.Z`. To update, run the same command again, with `--force` if cargo reports that the package is already installed. A build from git can report version 0.0.0, because the version is only stamped at release time.

### Prebuilt binary

Download `sonarr-mcp-<platform>` (`.exe` on Windows; platforms are `linux-x64`, `linux-arm64`, `darwin-x64`, `darwin-arm64`, `win32-x64`) from the [GitHub Releases](https://github.com/OrellBuehler/sonarr-mcp/releases) page, check it against `SHA256SUMS`, make it executable (`chmod +x`) and register its path. Like the `cargo install` binary, it runs without Node.

```bash
sha256sum --check --ignore-missing SHA256SUMS
chmod +x sonarr-mcp-linux-x64

claude mcp add sonarr \
  --env SONARR_URL=http://your-sonarr-host:8989 \
  --env SONARR_API_KEY=your-api-key \
  -- /path/to/sonarr-mcp-linux-x64
```

See [Usage with Claude Code](#usage-with-claude-code) for the equivalent JSON config. For any other MCP client, run the binary (or `npx -y @orellbuehler/sonarr-mcp@latest`) with `SONARR_URL` and `SONARR_API_KEY` set in the environment.

If Sonarr runs behind a reverse proxy with a URL base, include it in `SONARR_URL` (e.g. `https://media.example.com/sonarr`).

## Environment variables

| Variable         | Required | Description                                                                                                    |
| ---------------- | -------- | -------------------------------------------------------------------------------------------------------------- |
| `SONARR_URL`     | yes      | Base URL of your Sonarr instance, e.g. `http://192.168.1.10:8989`. `http://` is assumed if no scheme is given. |
| `SONARR_SERVER`  | –        | Accepted as an alias for `SONARR_URL`.                                                                         |
| `SONARR_API_KEY` | yes      | API key from Settings > General > Security.                                                                    |

The server speaks stdio only — it is a single-user, single-instance server. It is never asked for your key over the network; the key is read from the environment and sent to Sonarr as the `X-Api-Key` header. Redirects are not followed, so the key is never forwarded to another host — point `SONARR_URL` at the final address, including the URL base.

## Usage with Claude Code

`claude mcp add` (see [Install](#install)) registers the server for you. The equivalent JSON for a project `.mcp.json`, or under `mcpServers` in `~/.claude.json`, with `npx`:

```json
{
  "mcpServers": {
    "sonarr": {
      "command": "npx",
      "args": ["-y", "@orellbuehler/sonarr-mcp@latest"],
      "env": {
        "SONARR_URL": "http://your-sonarr-host:8989",
        "SONARR_API_KEY": "your-api-key"
      }
    }
  }
}
```

With the `cargo install` binary or a download, set `command` to its absolute path and drop `args`:

```json
{
  "mcpServers": {
    "sonarr": {
      "command": "/home/you/.cargo/bin/sonarr-mcp",
      "env": {
        "SONARR_URL": "http://your-sonarr-host:8989",
        "SONARR_API_KEY": "your-api-key"
      }
    }
  }
}
```

Claude Desktop uses the same shape in `claude_desktop_config.json`.

## Available tools

| Category           | Tools                                                                                                                                                                                                                                                                                                                                        |
| ------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Series             | `list_series`, `get_series`, `lookup_series`, `add_series`, `update_series`, `delete_series`, `edit_series_bulk`, `delete_series_bulk`, `get_series_folder`, `set_season_monitored`                                                                                                                                                          |
| Episodes           | `list_episodes`, `get_episode`, `set_episodes_monitored`                                                                                                                                                                                                                                                                                     |
| Episode files      | `list_episode_files`, `get_episode_file`, `delete_episode_file`, `delete_episode_files`, `update_episode_files`                                                                                                                                                                                                                              |
| Calendar & wanted  | `get_calendar`, `get_missing_episodes`, `get_cutoff_unmet_episodes`                                                                                                                                                                                                                                                                          |
| Queue              | `get_queue`, `get_queue_details`, `get_queue_status`, `remove_queue_item`, `remove_queue_items`, `grab_queue_item`, `grab_queue_items`                                                                                                                                                                                                       |
| History            | `get_history`, `get_history_since`, `get_series_history`, `mark_history_item_failed`                                                                                                                                                                                                                                                         |
| Blocklist          | `get_blocklist`, `remove_blocklist_item`, `remove_blocklist_items`                                                                                                                                                                                                                                                                           |
| Search & releases  | `search_releases`, `grab_release`, `get_manual_import_candidates`, `get_rename_preview`, `parse_release_title`                                                                                                                                                                                                                               |
| Commands           | `run_command`, `list_commands`, `get_command`, `cancel_command`, `refresh_series`, `rescan_series`, `search_series`, `search_season`, `search_episodes`, `list_scheduled_tasks`, `get_scheduled_task`                                                                                                                                        |
| Quality profiles   | `list_quality_profiles`, `get_quality_profile`, `get_quality_profile_schema`, `create_quality_profile`, `update_quality_profile`, `delete_quality_profile`                                                                                                                                                                                   |
| Quality & formats  | `list_quality_definitions`, `update_quality_definitions`, `list_custom_formats`, `get_custom_format`, `get_custom_format_schema`, `create_custom_format`, `update_custom_format`, `delete_custom_format`                                                                                                                                     |
| Release rules      | `list_release_profiles`, `create_release_profile`, `update_release_profile`, `delete_release_profile`, `list_delay_profiles`, `list_languages`                                                                                                                                                                                               |
| Indexers           | `list_indexers`, `get_indexer`, `get_indexer_schema`, `create_indexer`, `update_indexer`, `delete_indexer`, `test_indexer`                                                                                                                                                                                                                   |
| Download clients   | `list_download_clients`, `get_download_client`, `get_download_client_schema`, `create_download_client`, `update_download_client`, `delete_download_client`, `test_download_client`                                                                                                                                                           |
| Import lists       | `list_import_lists`, `get_import_list`, `get_import_list_schema`, `create_import_list`, `update_import_list`, `delete_import_list`, `test_import_list`                                                                                                                                                                                       |
| Notifications      | `list_notifications`, `get_notification`, `get_notification_schema`, `create_notification`, `update_notification`, `delete_notification`, `test_notification`                                                                                                                                                                                |
| Root folders       | `list_root_folders`, `get_root_folder`, `add_root_folder`, `delete_root_folder`                                                                                                                                                                                                                                                              |
| Tags               | `list_tags`, `list_tag_details`, `create_tag`, `update_tag`, `delete_tag`                                                                                                                                                                                                                                                                    |
| Exclusions & paths | `list_import_list_exclusions`, `add_import_list_exclusion`, `delete_import_list_exclusion`, `list_remote_path_mappings`, `add_remote_path_mapping`, `delete_remote_path_mapping`                                                                                                                                                             |
| Configuration      | `get_naming_config`, `update_naming_config`, `get_naming_examples`, `get_media_management_config`, `update_media_management_config`, `get_indexer_config`, `update_indexer_config`, `get_download_client_config`, `update_download_client_config`, `get_import_list_config`, `update_import_list_config`, `get_host_config`, `get_ui_config` |
| System             | `get_system_status`, `get_health`, `get_disk_space`, `get_updates`, `list_logs`, `list_log_files`, `get_log_file`, `list_backups`, `restart_sonarr`                                                                                                                                                                                          |

### Notes

- **List tools return summaries.** `list_series`, `list_episodes`, `get_calendar`, `search_releases` and the wanted lists strip images, overviews and alternate titles so a large library still fits in context. Pass `detailed: true`, or use the matching `get_*` tool, when you need the full object.
- **Ids.** Sonarr series ids are not TVDB ids. `lookup_series` returns `tvdbId` (what `add_series` takes); everything else takes the Sonarr `id` from `list_series`.
- **Searching.** `search_series`, `search_season` and `search_episodes` queue Sonarr's own automatic search and return a command id — poll it with `get_command`. `search_releases` instead queries indexers live and returns the candidate releases for you to pick from, which you then send with `grab_release`.
- **Provider configuration.** Indexers, download clients, import lists and notifications are configured through an implementation-specific `fields` array. Call `get_*_schema` for the template, then pass the whole object to `create_*`; for updates, fetch with `get_*`, change what you need, and send it back.
- **Secrets are redacted.** Config and provider tools never return secrets: the host config's API key and passwords, provider fields Sonarr marks as private (API key, password, username), fields whose name looks secret (`apiKey`, `passkey`, `token`, `cookie`, `webHookUrl`, ...) and credentials embedded in URLs all come back as `[redacted]`. Leave those values untouched when you send an object to `update_*` — the server swaps each placeholder for the value Sonarr has stored before saving, and refuses the write if there is none. `create_*` rejects placeholders outright.
- **Commands are allowlisted.** `run_command` only queues library and maintenance commands (refresh, rescan, searches, RSS sync, rename, import, housekeeping, health check, backup). `ApplicationUpdate`, `ResetApiKey`, log deletion and the like are not available.
- **Destructive operations are explicit.** `delete_series`, `delete_series_bulk` and the queue tools only touch files on disk when you pass `delete_files` / `remove_from_client`, and both default to `false`. Every tool carries MCP annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`) so clients can ask before running the risky ones. `restart_sonarr` is included; there is deliberately no shutdown, restore-backup or update-install tool.
- **Sonarr v4.** The v3 API paths are what Sonarr v4 serves, so this works against both v3 and v4. A handful of endpoints in the published spec (language profiles) exist only on v3 and are not exposed.

## Development

```bash
cargo build --release   # target/release/sonarr-mcp
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
scripts/update-openapi.sh [tag]   # pin sonarr-openapi.json to a Sonarr release
scripts/check-api.sh              # check the tools against the pinned API spec
```

`sonarr-openapi.json` is a vendored copy of the [Sonarr v3 OpenAPI spec](https://sonarr.tv/docs/api/) and is the reference for tool parameters — it is not used at runtime. It is pinned to a release tag (`sonarr-openapi.version`); CI checks the tools' requests against it and a weekly workflow opens an `api-drift` issue when Sonarr releases a newer stable version or changes an endpoint the tools use.

### Releasing

Run Actions > Publish > Run workflow with the version (or `gh workflow run publish.yml -f version=X.Y.Z`).
It builds, publishes to npm, creates the tag and GitHub release, and smoke-tests the published
package; `dry_run` stops before publishing. The version committed in `Cargo.toml` and `package.json`
is a `0.0.0` placeholder, stamped at build time by `scripts/set-version.sh`.

## License

MIT
