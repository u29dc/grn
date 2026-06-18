> `grn` is a Rust CLI for agents that reads Granola folders, meeting notes, summaries, and transcripts through the public Granola API.

## 1. Documentation

- Primary references: [Granola API](https://docs.granola.ai/introduction), [List Notes](https://docs.granola.ai/api-reference/list-notes), [Get Note](https://docs.granola.ai/api-reference/get-note), [List Folders](https://docs.granola.ai/api-reference/list-folders), [OpenAPI](https://docs.granola.ai/api-reference/openapi.json)
- Local source-of-truth files: [`src/cli.rs`](src/cli.rs), [`src/tool_registry.rs`](src/tool_registry.rs), [`src/granola_api.rs`](src/granola_api.rs), [`src/config.rs`](src/config.rs), [`tests/cli_contract.rs`](tests/cli_contract.rs), [`package.json`](package.json)
- Use `grn tools`, `grn health`, and `grn config show` as the live command and runtime contract.

## 2. Repository Structure

```text
.
├── src/
│   ├── commands/            thin CLI adapters
│   ├── cli.rs               clap grammar and global flags
│   ├── config.rs            runtime path, env, TOML, and secret resolution
│   ├── envelope.rs          JSON and Toon envelope contract
│   ├── granola_api.rs       Granola REST transport
│   └── tool_registry.rs     `grn tools` metadata source
├── tests/                   CLI contract and mocked API tests
├── grn.config.template.toml small runtime config template
└── AGENTS.md                canonical repo-level agent instructions
```

- Keep [`src/commands/`](src/commands/) thin. Granola transport belongs in [`src/granola_api.rs`](src/granola_api.rs), runtime state in [`src/config.rs`](src/config.rs), and public metadata in [`src/tool_registry.rs`](src/tool_registry.rs).
- Treat [`tests/cli_contract.rs`](tests/cli_contract.rs) as the public contract suite.
- Keep [`README.md`](README.md) and [`CLAUDE.md`](CLAUDE.md) symlinked to [`AGENTS.md`](AGENTS.md).

## 3. Stack

| Layer | Choice | Notes |
| --- | --- | --- |
| Runtime | Rust 2024 | single binary crate with `unsafe_code = "forbid"` |
| CLI | `clap` | JSON-default non-interactive command surface |
| HTTP | blocking `reqwest` with rustls | Granola REST endpoints |
| Output | `serde_json` and `toon-format` | default JSON envelope, optional `--toon` |
| JS tooling | Bun + Husky + commitlint + lint-staged | wrappers, hooks, and quality gate |

## 4. Commands

- `bun install` installs JS tooling and Husky hooks.
- `cargo run -- tools` prints the registry-backed tool catalog.
- `cargo run -- health` checks local config and API readiness.
- `cargo run -- folders list --page-size 1` tests a minimal folder read.
- `cargo run -- notes list --page-size 1` tests a minimal note read.
- `bun run util:check` runs the required completion gate.
- `bun run build` builds release mode and installs `grn` into `${GRN_HOME:-${TOOLS_HOME:-$HOME/.tools}/grn}`.

## 5. Architecture

- [`src/main.rs`](src/main.rs) parses CLI input, dispatches subcommands, emits one envelope, and maps exit codes.
- [`src/envelope.rs`](src/envelope.rs) owns the public envelope shape `{ ok, data | error, meta }`.
- [`src/tool_registry.rs`](src/tool_registry.rs) is the single source for `grn tools`. Keep command strings, examples, schemas, and flags synchronized with [`src/cli.rs`](src/cli.rs) and [`tests/cli_contract.rs`](tests/cli_contract.rs).
- [`src/granola_api.rs`](src/granola_api.rs) owns URL construction, bearer auth, HTTP status mapping, and JSON decoding.
- [`src/config.rs`](src/config.rs) resolves `GRN_HOME`, `.env`, `grn.config.toml`, and masked secret provenance.
- Default stdout is exactly one compact JSON envelope. `--toon` emits the same envelope as Toon. Logs and diagnostics belong on stderr.

## 6. Runtime and State

- Home resolution: `--home` -> `GRN_HOME` -> `TOOLS_HOME/grn` -> `$HOME/.tools/grn`.
- Runtime files: `$GRN_HOME/grn.config.toml`, `$GRN_HOME/.env`, and optional `$GRN_HOME/tmp`.
- Settings precedence: CLI base URL override -> process env -> `.env` -> `grn.config.toml` -> built-in defaults.
- Supported env vars: `GRN_API_KEY`, `GRN_API_BASE_URL`, `GRN_REQUEST_TIMEOUT_MS`, and `GRN_DEFAULT_PAGE_SIZE`.
- Keep secrets in `GRN_API_KEY` or `$GRN_HOME/.env` by default. `config show`, `config validate`, and `health` must only show masked secret provenance.

## 7. Conventions

- Preserve JSON-default stdout and optional `--toon`.
- Do not add generic `--text`, `--format`, table, CSV, or TSV output modes.
- Keep command payloads camelCase even when the upstream API uses snake_case.
- Use Granola's API noun `notes`; do not add `meetings` aliases unless the command surface is intentionally expanded.
- `notes get` requests transcript data by default.

## 8. Constraints

- Never commit API keys, `.env`, runtime config containing secrets, `/Users/han/.tools/grn`, or real note payloads.
- Do not invent Granola mutations; the reviewed public API is read-only.
- Do not model Granola speaker sources as closed enums. The upstream docs warn that transcript speaker shapes can expand.
- Treat [`src/envelope.rs`](src/envelope.rs), [`src/tool_registry.rs`](src/tool_registry.rs), and [`tests/cli_contract.rs`](tests/cli_contract.rs) as high-risk contract files.

## 9. Validation

- Required gate: `bun run util:check`.
- CLI surface, envelope, config, or registry changes: run `cargo test --test cli_contract`, `cargo run -- tools`, and `cargo run -- tools notes.get --toon`.
- Runtime smoke after build: `/Users/han/.tools/grn/grn health`, `/Users/han/.tools/grn/grn folders list --page-size 1`, and `/Users/han/.tools/grn/grn notes list --page-size 1`.
- If live API smoke is skipped, state that clearly and describe the residual risk.
