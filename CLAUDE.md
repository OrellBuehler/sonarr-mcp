# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A STDIO MCP server that exposes the Sonarr v3 REST API as tools for AI agents: series and episode
management, the download queue, interactive release search, quality profiles, provider configuration
and system diagnostics. A Rust crate (ported from TypeScript in 0.3.0) that builds the binary
`sonarr-mcp`. It is distributed three ways: GitHub Release assets, `cargo install --git`, and the npm
package `@orellbuehler/sonarr-mcp`, which bundles the prebuilt binaries for five platforms behind a
tiny Node launcher (`bin/sonarr-mcp.js`). See `README.md` for the tool catalog and env-var reference.

## Commands

```bash
cargo build --release                        # target/release/sonarr-mcp
cargo test                                   # all unit and integration tests
cargo fmt --check                            # cargo fmt to fix
cargo clippy --all-targets -- -D warnings
scripts/check-npm-package.sh                 # needs binaries/linux-x64/sonarr-mcp (see below)
scripts/update-openapi.sh [tag]              # pin sonarr-openapi.json to a Sonarr release (default: latest stable)
scripts/check-api.sh                         # tests with request logging, then the API contract check
```

Run a single test file or pattern:

```bash
cargo test --test series
cargo test --test series set_season_monitored
```

CI (`.github/workflows/ci.yml`) runs fmt, clippy, test, a build of all five targets (`build.yml`, a
reusable workflow also used by `publish.yml`) and `scripts/check-npm-package.sh`. Run fmt, clippy and
test locally before committing.

## Disk hygiene

`target/` grows to several GB. When work in this repo is finished, run `cargo clean`, and remove any
temporary worktrees (`git worktree remove`).

## Architecture

Request flow: `main.rs` reads `Config::from_env()`, builds one `SonarrClient` into a `Ctx`, builds the
registry with `server.rs:build_registry`, wraps it in `SonarrServer` and serves it over stdio with
`rmcp`. Every tool goes through the one REST client.

- **`src/main.rs`** - entry point. Stdio transport only (single-user). Prints the config error to
  stderr and exits 1 if `SONARR_URL`/`SONARR_SERVER` or `SONARR_API_KEY` is missing.
- **`src/config.rs`** - `Config::from_lookup` reads the env. The base URL is normalized by the client
  (adds `http://`, strips trailing slashes).
- **`src/sonarr/client.rs`** - `SonarrClient`, a thin `reqwest` wrapper (rustls with the `ring`
  provider). Auth is the `X-Api-Key` header. `get`/`post`/`put`/`delete` return parsed JSON (or text
  for non-JSON responses) and `{"success": true}` for 204 and empty bodies. Redirects are never
  followed, so the API key is never forwarded to another origin. `fetch_text` is used for log files.
  Non-2xx responses become errors with the response body in the message, with the API key redacted.
- **`src/sonarr/format.rs`** - shared helpers: `Qs` (arrays are **repeated** as separate query params,
  which is what ASP.NET model binding expects), `prune`, `summarize_series`/`summarize_episode`/
  `summarize_release`, `summarize_list` (maps a bare array or a paged `{ records }` envelope), and
  the redaction helpers (`redact_secrets`, `redact_provider`, `has_redacted`, `restore_redacted`).
- **`src/js.rs`, `src/jsonparse.rs`** - helpers that reproduce JavaScript semantics (number
  formatting, `JSON.stringify` output, `String(v)`, `URLSearchParams` encoding, V8's `JSON.parse`
  error messages). The port keeps the output of the original TypeScript server byte for byte, so
  keep using these instead of the plain `serde_json`/`format!` equivalents.
- **`src/registry.rs`** - `Registry::tool(name, description, schema, Ann, handler)` collects tools;
  `Registry::call` validates arguments against the schema, runs the handler and returns an
  `Outcome { text, is_error }`. Handlers are `async fn(Ctx, Args) -> Result<Value>`. `Ann` is the
  annotation preset: `Read`, `Write`, `Update`, `Delete`, `Destructive`.
- **`src/schema.rs`** - the schema DSL: `string()`, `int()`, `number()`, `boolean()`,
  `string_enum(&[..])`, `array(..)`, `object(vec![("field", schema)])`, `record()` (free-form
  object), with chained `.optional()`, `.describe()`, `.default()`, `.min()`, `.max()`, `.regex()`.
  One `S` produces both the MCP JSON input schema and the argument validation, whose error messages
  follow the wording of the former TypeScript/Zod server.
- **`src/server.rs`** - `build_registry` calls every `tools::*::register`; `SonarrServer` implements
  rmcp's `ServerHandler` on top of the registry. `serverInfo.version` is `env!("CARGO_PKG_VERSION")`.
- **`src/tools/*.rs`** - one module per area, each exporting `register(&mut Registry)`: `series`,
  `episodes`, `calendar`, `queue`, `history`, `wanted`, `blocklist`, `commands`, `releases`,
  `profiles`, `providers`, `organization`, `settings`, `system`. Shared schema pieces and helpers
  are in `src/tools/shared.rs`.
- **`sonarr-openapi.json`** - vendored copy of the Sonarr v3 OpenAPI spec, the reference for paths,
  query params and body schemas. Not used at runtime. Pinned to a release tag, see "API coverage and drift".

`providers.rs` and `settings.rs` generate their tools from a table rather than repeating
near-identical handlers: providers get the same 7 tools each (list/get/schema/create/update/delete/
test), config sections get `get_*` plus `update_*` when writable.

## API coverage and drift

- `sonarr-openapi.json` is the Sonarr spec of the release tag in `sonarr-openapi.version`, from `Sonarr/Sonarr`
  (`scripts/update-openapi.sh [tag]`, default the latest stable release). CI fails if the file is not
  byte-identical to that tag's spec (`scripts/check-openapi.sh`), so never edit it by hand.
- With `SONARR_ENDPOINT_LOG` set, the test harness (`Env::call`) logs every request a tool makes.
  `scripts/api-contract.py` matches that log against the spec and fails for a request that is not in
  the spec, a deprecated operation, a query parameter the spec does not list, a tool no test calls,
  and a spec operation that has neither a tool nor a line in `api-scope.txt`. CI runs it after the
  tests; locally run `scripts/check-api.sh`. A tool's endpoints only count when a test exercises
  them, so every request branch of a tool needs a test (`tests/api_paths.rs` holds the smoke cases).
- `api-scope.txt` accounts for every operation without a tool: `[out of scope]` and
  `[not covered yet]` (the backlog; remove a line when a tool covers it). A line is `[METHOD ]path`,
  `*` matches anything. `[spec gaps]` holds the exact problem lines that are the spec's fault. Stale
  lines fail.
- `api-drift.yml` runs weekly and on demand: it compares the pinned spec with the spec of the latest
  stable release (`scripts/api-drift.py`) and opens or updates the one `api-drift` issue when a newer
  stable release exists or an operation the tools use changed. Pre-releases are ignored.
- To move to a new release: `scripts/update-openapi.sh [tag]` (prints what changed for the
  operations the tools use), then `scripts/check-api.sh`, give every new operation a tool or a line
  in `api-scope.txt` and adapt the tools whose operations changed.

## Conventions

- **Every tool has an annotation preset.** Use `Read`, `Write`, `Update` (idempotent write), `Delete`
  (destructive, idempotent) or `Destructive`; `tests/server.rs` fails when the annotations contradict
  the tool's name prefix.
- **Ids that end up in a URL path are positive integers** (`int().gt(0.0)`), and config ids taken from
  a passthrough object are validated the same way before they are interpolated.
- **Secrets never reach the agent.** Config sections go through `redact_secrets` and every provider
  response through `redact_provider`, which replace secret values with `[redacted]` (fields whose
  `privacy` is not `normal`, secret-looking names, credentials inside URLs). Writes must never store
  that placeholder: `update_*`/`test_*` provider tools call `restore_redacted` to swap placeholders
  for the stored values read from Sonarr, and `create_*` and the config updates reject them.
- **`run_command` is limited to the `COMMANDS` allowlist** in `src/tools/commands.rs`. Do not add
  commands that touch the host (`ApplicationUpdate`, `ResetApiKey`, log deletion).
- **Tool params are `snake_case`; Sonarr's JSON is `camelCase`.** Handlers translate at the boundary.
- **List tools summarize by default.** Sonarr resources are very large (images, overviews, alternate
  titles, per-season statistics). Any tool that can return many objects must summarize and offer
  `detailed: true` for the raw payload.
- **Partial updates are read-modify-write.** Sonarr's PUT endpoints replace the whole resource, so
  `update_series` and `set_season_monitored` GET the current object, merge the given fields with
  `prune`, and PUT it back. Do the same for any new update tool.
- **Complex provider bodies are passthrough.** Indexers, download clients, import lists,
  notifications, quality profiles, custom formats and config sections take a `record()` object
  rather than an enumerated schema - their shape is implementation-specific and comes from the
  matching `/schema` endpoint.
- **Don't add comments or docstrings** (per global preference).
- **Destructive defaults are safe.** File deletion and download-client removal must be opt-in
  parameters that default to the non-destructive choice, and the tool description must say so. Do not
  add tools for shutdown, backup restore or update installation.
- **Secrets:** the repo is public. Never log the API key; only read it from env. Tests use fake
  credentials.
- **Versions:** the committed version is the placeholder `0.0.0` in `Cargo.toml`, `Cargo.lock` and
  `package.json`; never bump it. A release stamps the real version at build time with
  `scripts/set-version.sh X.Y.Z` (`scripts/check-npm-package.sh` checks both files agree).

## Releasing

Actions > Publish > Run workflow > version (or `gh workflow run publish.yml -f version=X.Y.Z`),
from `main`. It builds with that version, tests, publishes to npm (retried on Sigstore flakes), then
creates the tag `vX.Y.Z` and the GitHub release with the binaries. After publishing it installs the
package with `npx` on Linux, macOS and Windows and checks `initialize` and `tools/list`
(`scripts/smoke-test.mjs`). Tick `dry_run` to build, test, `npm publish --dry-run` and smoke-test the
packed tarball without publishing. Drafting a release in the GitHub UI also publishes (version = tag
without the `v`). Dependabot patch and minor PRs merge themselves once CI passes
(`dependabot-automerge.yml`).

## Tests

Integration tests live in `tests/*.rs`, one per tool area, plus `client.rs` and `server.rs`;
`tests/common/mod.rs` holds the shared harness. Config, format, schema and JSON-parse unit tests sit
next to their code. Tool tests run the real registry against a wiremock server:
`env(register)` starts the server with the tools registered, `e.script(vec![ok(json!(..))])` queues
replies in order, `e.call("tool", json!({..}))` runs a tool, and `e.url(i)`, `e.method(i)` and
`e.body(i)` assert the exact path with query, method and body of each request. Assert both the
outgoing request and the output shaping. `server.rs` guards against duplicate tool names across
groups, checks the tool order and counts, and checks the annotations.

## npm package and CI

`package.json` has no dependencies and no scripts. `bin/sonarr-mcp.js` resolves
`binaries/<platform>-<arch>/sonarr-mcp[.exe]`, spawns it with inherited stdio, forwards
SIGINT/SIGTERM/SIGHUP and mirrors its exit code or signal. `binaries/` is gitignored build output
filled by CI (`linux-x64`, `linux-arm64` as static musl builds, `darwin-x64`, `darwin-arm64`,
`win32-x64`). To try the package locally, build a release binary, copy it to
`binaries/linux-x64/sonarr-mcp` (the directory for your platform) and run
`scripts/check-npm-package.sh`; delete `binaries/` afterwards.

`publish.yml` (manual dispatch, or a GitHub release) builds all targets through `build.yml`, lays the
artifacts out under `binaries/`, tests, publishes to npm with trusted publishing (skipping a version
already on npm) and attaches the binaries and `SHA256SUMS` to the release; see "Releasing". Every
action is pinned to a full commit SHA with the version as a trailing comment.
