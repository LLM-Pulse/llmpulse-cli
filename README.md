# LLM Pulse CLI

`llmpulse` is the native Rust command-line client for the [LLM Pulse API](https://llmpulse.ai/api-docs). It queries visibility metrics, mentions, citations, sentiment, AI traffic, live web analytics, Search Console, recommendations, GEO Writer tasks, and webhooks from a terminal or CI job.

## Install

```bash
npm install -g @llmpulse/cli    # or: pnpm add -g @llmpulse/cli, bun add -g @llmpulse/cli
```

The npm package installs the native binary for your platform. You can also download the archive for your platform from [GitHub Releases](https://github.com/LLM-Pulse/llmpulse-cli/releases). Extract it, then move `llmpulse` or `llmpulse.exe` to a directory on your `PATH`.

To install from source with Cargo:

```bash
cargo install --git https://github.com/LLM-Pulse/llmpulse-cli --tag v2.14.0 --locked
```

You can also run the container locally:

```bash
docker build -t llmpulse-cli .
docker run --rm -e LLMPULSE_API_KEY llmpulse-cli ping
```

Each release includes archives for macOS on Intel and Apple silicon, Linux on x86-64, and Windows on x86-64, and publishes the same binaries to npm.

## Set up the CLI

Get an API key from the [LLM Pulse dashboard](https://llmpulse.ai/app/api_keys), then run:

```bash
llmpulse login
llmpulse status
```

`login` verifies the key, asks you to choose a default project, and writes `~/.llmpulse/config.json`. Existing configuration and profiles from the TypeScript CLI continue to work.

## Common commands

```bash
# Visibility summary for the default project
llmpulse metrics summary --range 28

# Every citation in CSV format
llmpulse dimensions citations --all --format csv > citations.csv

# AI referral traffic from connected analytics
llmpulse metrics ai-traffic --range 30

# Live query against the project's connected web analytics provider
llmpulse web-analytics schema
llmpulse web-analytics query --query '{"metrics":["visitors"],"date_range":"7d","dimensions":["visit:source"]}'
llmpulse web-analytics query --query 'SELECT event, count() FROM events GROUP BY event LIMIT 10'

# Top Google Search Console queries
llmpulse search-console queries --range 30 --per-page 50

# Launch and inspect recommendations
llmpulse recommendations launch --recommendation-type ai_visibility
llmpulse recommendations list

# Subscribe a webhook endpoint
llmpulse webhooks create \
  --event-type mention.created \
  --target-url https://example.com/webhooks/llmpulse
```

## Command groups

| Command | Purpose |
| --- | --- |
| `status`, `diff`, `report`, `watch` | Project summaries and terminal reports |
| `dimensions` | Projects, competitors, prompts, executions, sources, mentions, citations, locales, models, and bots |
| `metrics` | Timeseries, summary, prompt performance, share of voice, top sources, AI crawler traffic, and AI referral traffic |
| `search-console` | Search Console properties (including creator Platform Properties), summary, timeseries, queries, pages, rows (`--scope generativeAi`, `webMultimodal`, `brandedClassification`), native `schema` and `query` passthrough, and the `ai-comparison`, `bing-comparison` (Google vs Bing), opportunities, cannibalization, decay, brand-split and ai-visibility-gaps reports (`--property` reads one or combines several) |
| `bing-webmaster` | Synced Bing Webmaster Tools summary, timeseries, top queries and top pages of the project's primary site (`--site` reads another connected site) |
| `fact-check` | Fact Check runs (list and launch), summary, findings (run, fact sheet, status and model filters), one finding's detail, the facts answers are checked against and custom fact sheets |
| `web-analytics` | Live native queries against the project's connected web analytics provider (GA4, Adobe, Matomo, PostHog, Plausible, Piano) |
| `citations` | Grouped citation intelligence, citing-domain mention share, URL details, occurrences, and cached content |
| `answers`, `sentiments` | AI responses, sentiment records, and sentiment by topic and by tag |
| `reputation` | Reputation reports: list and inspect |
| `studies` | Custom AI studies: list and inspect |
| `recommendations` | Recommendation runs, generation, and item status (complete, archive, restore) |
| `custom-reports` | Custom reports: list, read with widget data, and send now |
| `intelligence-tasks` | GEO Writer tasks: have the AI write one, save your own text, edit its document by blocks, regenerate, archive or delete it, and `send-to-cms`, which sends a finished article or update to the connected WordPress site as a draft |
| `cms` | Posts and pages of the project's connected WordPress site: list and get (`cms list` takes `--page` and `--per-page`, at most 50, but not `--all`) |
| `geo-audits` | GEO audits: runs, findings, comparisons, issues and alerts |
| `agent-readiness` | 5-level Agent Readiness snapshots, scans, page checks, and single-URL checks |
| `agent-simulations` | Launch and inspect Agent Simulation runs |
| `crawl` | Site Crawler runs, live telemetry, diffs, issues, URL explorer, extractions, and exports |
| `projects`, `prompts`, `competitors`, `collections` | Project setup, deletion and resource management, including manual prompt categorization, competitor suggestions, and competitor content |
| `locations` | Tracking locations: list, look up, create, rename, and delete |
| `annotations` | Timeline annotation management |
| `url-lists` | URL lists: list them with their citation numbers, read one with its summary and entries, create, update and delete them, and add or remove entries (`--entry` repeated, or `--entries-file` with a JSON array) |
| `agent-traffic` | AI bot and search crawler traffic: per URL, by URL segment, against AI referral visits, crawl health, and bulk CSV or Parquet exports |
| `url-segmentations` | URL Segmentation dimensions: list, preview rules or DSL without saving, create, update and delete |
| `on-demand` | Enterprise On-Demand API: credit balance, and batches to create, follow and read |
| `team` | Team members and pending invitations: list, invite, revoke and remove |
| `account` | Plan, quota usage, and rate limits for the account |
| `api-keys` | Your API keys: list, create a key limited to some projects (its token is printed once), and revoke |
| `store` | Store app endpoints: store connection, AI-referred orders, and catalog prompt suggestions |
| `reports` | Technical GEO reports: create, list, and inspect them, and edit or revert llms.txt files |
| `webhooks` | Subscriptions and sample payloads |
| `export` | Full JSON and CSV exports |
| `api` | Direct access to any REST path |

Run `llmpulse <command> --help` for command-specific flags.

## Output

Commands accept `--format json`, `--format table`, or `--format csv`. List commands also accept `--page`, `--per-page`, and `--all`.

```bash
llmpulse metrics summary --format json | jq '.summary'
llmpulse dimensions mentions --format table
llmpulse answers list --all --format csv > answers.csv
```

CSV output prefixes cells that begin with spreadsheet formula characters. This prevents exported API text from being evaluated as a formula when opened in spreadsheet software.

## Configuration

Configuration lives in `~/.llmpulse/config.json`. Profile files live in `~/.llmpulse/profiles/`.

```bash
llmpulse config set api_key llmpulse_xxx
llmpulse config set default_project_id 123
llmpulse config use production
llmpulse config show
```

Resolution order is command flag, environment variable, active profile, base configuration, then the default value.

| Setting | Environment variable | Default |
| --- | --- | --- |
| `api_key` | `LLMPULSE_API_KEY` | None |
| `base_url` | `LLMPULSE_BASE_URL` | `https://api.llmpulse.ai/api/v1` |
| `default_project_id` | `LLMPULSE_PROJECT_ID` | None |

The CLI accepts HTTPS API URLs. Plain HTTP is limited to localhost for local testing so an API key cannot be sent over an unencrypted remote connection.

## Direct REST calls

The typed commands cover all REST operations in the OpenAPI document. The `api` command is useful for new parameters or automation that needs the response envelope unchanged.

```bash
llmpulse api get /metrics/summary \
  --query project_id=123 \
  --query range=28

llmpulse api post /recommendations \
  --body '{"project_id":123,"recommendation_type":"ai_visibility"}'
```

Paths must be relative to the configured API base URL.

## Shell completions

```bash
llmpulse completions bash > ~/.local/share/bash-completion/completions/llmpulse
llmpulse completions zsh > ~/.zfunc/_llmpulse
llmpulse completions fish > ~/.config/fish/completions/llmpulse.fish
```

## Development

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
cargo build --release --locked
```

The API parity test reads the bundled `openapi.json` snapshot and fails when a REST operation is missing from the Rust manifest. In the LLM Pulse monorepo, it also checks that the snapshot matches `public/openapi.json`. MCP and OAuth endpoints are protocol surfaces and are intentionally excluded from CLI parity.

## Related LLM Pulse repositories

- **[llmpulse-mcp](https://github.com/LLM-Pulse/llmpulse-mcp)**: Runnable MCP server wrapper for Claude, ChatGPT, Cursor, VS Code, Codex and Gemini CLI
- **[llm-pulse-plugin](https://github.com/LLM-Pulse/llm-pulse-plugin)**: Official LLM Pulse plugin for Cursor and Grok Bot
- **[n8n-nodes-llmpulse](https://github.com/LLM-Pulse/n8n-nodes-llmpulse)**: Official n8n community node and webhook triggers for LLM Pulse
- **[llmpulse-tracking-strategy-builder](https://github.com/LLM-Pulse/llmpulse-tracking-strategy-builder)**: Agent skill for building an AI visibility tracking strategy on LLM Pulse
- **[LLM-Pulse.github.io](https://github.com/LLM-Pulse/LLM-Pulse.github.io)**: Public API documentation, OpenAPI specs and AI search guide
- **Official REST API SDKs**: [TypeScript](https://github.com/LLM-Pulse/llmpulse-typescript) · [Python](https://github.com/LLM-Pulse/llmpulse-python) · [Rust](https://github.com/LLM-Pulse/llmpulse-rust) · [Ruby](https://github.com/LLM-Pulse/llmpulse-ruby) · [PHP](https://github.com/LLM-Pulse/llmpulse-php)

## License

MIT. See [LICENSE](LICENSE).
