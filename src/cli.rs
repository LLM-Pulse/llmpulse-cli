use clap::{Args, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;

use crate::output::OutputFormat;

/// A string ID written into a request path stays one percent-encoded segment
/// and is never `.` or `..`, so it cannot reach another endpoint (LLM-4782).
pub fn path_segment(value: &str) -> Result<String, String> {
    if matches!(value, "" | "." | "..") {
        return Err("must be an ID: not empty, \".\" or \"..\"".into());
    }
    Ok(value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect())
}

#[derive(Debug, Parser)]
#[command(
    name = "llmpulse",
    version,
    about = "Command-line client for LLM Pulse AI visibility analytics",
    propagate_version = true
)]
pub struct Cli {
    #[command(flatten)]
    pub global: GlobalArgs,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Clone, Debug, Args)]
pub struct GlobalArgs {
    #[arg(short = 'k', long, global = true, hide_env_values = true)]
    pub api_key: Option<String>,
    #[arg(long, global = true)]
    pub base_url: Option<String>,
    #[arg(short = 'p', long, global = true)]
    pub project_id: Option<u64>,
    #[arg(
        short = 'f',
        long = "format",
        global = true,
        value_enum,
        default_value_t
    )]
    pub output: OutputFormat,
    #[arg(long, global = true)]
    pub page: Option<u32>,
    #[arg(long, global = true, value_parser = clap::value_parser!(u32).range(1..=100))]
    pub per_page: Option<u32>,
    #[arg(long, global = true)]
    pub all: bool,
    #[arg(short = 'v', long, global = true)]
    pub verbose: bool,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Configure an API key and default project interactively.
    Login,
    /// Show a compact project dashboard.
    Status(StatusArgs),
    /// Read or change local CLI configuration.
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// Check API connectivity and authentication.
    Ping,
    /// Query projects, prompts, mentions, citations, and other dimensions.
    Dimensions {
        #[command(subcommand)]
        command: DimensionsCommand,
    },
    /// Query visibility, share of voice, traffic, and model metrics.
    Metrics {
        #[command(subcommand)]
        command: MetricsCommand,
    },
    /// Query Google Search Console data.
    SearchConsole {
        #[command(subcommand)]
        command: SearchConsoleCommand,
    },
    /// Query the synced Bing Webmaster Tools data of the project's connected site.
    BingWebmaster {
        #[command(subcommand)]
        command: BingWebmasterCommand,
    },
    /// Read Fact Check: accuracy, the wrong claims AI answers make about the brand, and its facts.
    FactCheck {
        #[command(subcommand)]
        command: FactCheckCommand,
    },
    /// Query the project's connected web analytics provider live, in its own query format.
    WebAnalytics {
        #[command(subcommand)]
        command: WebAnalyticsCommand,
    },
    /// Query citation intelligence and cited-page evidence.
    Citations {
        #[command(subcommand)]
        command: CitationsCommand,
    },
    /// Query AI model responses.
    Answers {
        #[command(subcommand)]
        command: AnswersCommand,
    },
    /// Query sentiment records and the Sentiment page's topic and tag tables.
    Sentiments {
        #[command(subcommand)]
        command: SentimentsCommand,
    },
    /// List, inspect, and launch recommendation runs, and update an item's status.
    Recommendations {
        #[command(subcommand)]
        command: RecommendationsCommand,
    },
    /// List and read custom reports, or email one to its recipients now.
    CustomReports {
        #[command(subcommand)]
        command: CustomReportsCommand,
    },
    /// List, inspect, create, edit, and revert GEO Writer tasks, or send one to WordPress as a draft.
    IntelligenceTasks {
        #[command(subcommand)]
        command: IntelligenceTasksCommand,
    },
    /// Create, categorize, and delete prompts or assign tags.
    Prompts {
        #[command(subcommand)]
        command: PromptsCommand,
    },
    /// List, look up, create, rename, and delete tracking locations.
    Locations {
        #[command(subcommand)]
        command: LocationsCommand,
    },
    /// Create, update, and delete competitors.
    Competitors {
        #[command(subcommand)]
        command: CompetitorsCommand,
    },
    /// Create a project directly or through a draft.
    Projects {
        #[command(subcommand)]
        command: ProjectsCommand,
    },
    /// Create, update, and delete collections.
    Collections {
        #[command(subcommand)]
        command: CollectionsCommand,
    },
    /// List, create, update, and delete timeline annotations.
    Annotations {
        #[command(subcommand)]
        command: AnnotationsCommand,
    },
    /// List, inspect, create, update, and delete URL lists, and add or remove their entries.
    UrlLists {
        #[command(subcommand)]
        command: UrlListsCommand,
    },
    /// Inspect per-URL and segmented AI bot and search crawler traffic.
    AgentTraffic {
        #[command(subcommand)]
        command: AgentTrafficCommand,
    },
    /// List, preview, create, update, and delete Shared URL Segmentation dimensions.
    UrlSegmentations {
        #[command(subcommand)]
        command: UrlSegmentationsCommand,
    },
    /// List team members and pending invitations, invite by email, revoke an invitation or remove a member.
    Team {
        #[command(subcommand)]
        command: TeamCommand,
    },
    /// List your API keys, create a key limited to some of your projects, or revoke one.
    ApiKeys {
        #[command(subcommand)]
        command: ApiKeysCommand,
    },
    /// Read the posts and pages of the project's connected WordPress site.
    Cms {
        #[command(subcommand)]
        command: CmsCommand,
    },
    /// Match a store to its project, read or push AI-referred store orders, and manage catalog prompt suggestions.
    Store {
        #[command(subcommand)]
        command: StoreCommand,
    },
    /// Queue, list, and inspect technical GEO reports, and edit or revert llms.txt report files.
    Reports {
        #[command(subcommand)]
        command: ReportsCommand,
    },
    /// Create, run, and inspect GEO audits, their runs, findings, issues, and alerts.
    GeoAudits {
        #[command(subcommand)]
        command: GeoAuditsCommand,
    },
    /// Inspect 5-level Agent Readiness snapshots, run scans, list page checks, and check individual URLs.
    AgentReadiness {
        #[command(subcommand)]
        command: AgentReadinessCommand,
    },
    /// Launch and inspect synthetic Agent Simulation runs (Scale+ plan or above).
    AgentSimulations {
        #[command(subcommand)]
        command: AgentSimulationsCommand,
    },
    /// Manage webhook subscriptions and sample payloads.
    Webhooks {
        #[command(subcommand)]
        command: WebhooksCommand,
    },
    /// Enterprise On-Demand API credit balance and batch prompt execution.
    OnDemand {
        #[command(subcommand)]
        command: OnDemandCommand,
    },
    /// Technical SEO and GEO Site Crawler: launch, monitor, diff, query and export crawls.
    Crawl {
        #[command(subcommand)]
        command: CrawlCommand,
    },
    /// Show plan, quota usage, and rate limits for the account.
    Account,
    /// List and inspect reputation reports.
    Reputation {
        #[command(subcommand)]
        command: ReputationCommand,
    },
    /// List and inspect custom AI studies.
    Studies {
        #[command(subcommand)]
        command: StudiesCommand,
    },
    /// Compare two adjacent date ranges.
    Diff(DiffArgs),
    /// Generate a visibility report.
    Report(ReportArgs),
    /// Refresh the project dashboard on an interval.
    Watch(WatchArgs),
    /// Export project data to JSON and CSV files.
    Export(ExportArgs),
    /// Generate a shell completion script.
    Completions(CompletionsArgs),
    /// Call a REST endpoint directly.
    Api(ApiArgs),
}

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    Set { key: String, value: String },
    Get { key: String },
    Show,
    Use { profile: String },
    Profiles,
}

#[derive(Clone, Debug, Default, Args)]
pub struct DateArgs {
    #[arg(long)]
    pub range: Option<u32>,
    #[arg(long)]
    pub from: Option<String>,
    #[arg(long)]
    pub to: Option<String>,
}

#[derive(Clone, Debug, Default, Args)]
pub struct FilterArgs {
    #[arg(long)]
    pub model: Option<String>,
    /// One collection/tag ID, or a comma-separated list.
    #[arg(long)]
    pub collection_id: Option<String>,
    #[arg(long)]
    pub country_code: Option<String>,
    /// Saved location ID, comma-separated IDs, or "none" for country-level prompts.
    #[arg(long)]
    pub location_id: Option<String>,
    #[arg(long)]
    pub language_code: Option<String>,
    #[arg(long)]
    pub prompt: Option<u64>,
    #[arg(long)]
    pub prompt_type: Option<String>,
    #[arg(long)]
    pub brand_kind: Option<String>,
    #[command(flatten)]
    pub dates: DateArgs,
}

/// The filters the owned-media endpoints read: no prompt or prompt type.
#[derive(Clone, Debug, Default, Args)]
pub struct OwnedMediaFilterArgs {
    #[arg(long)]
    pub model: Option<String>,
    /// One collection/tag ID, or a comma-separated list.
    #[arg(long)]
    pub collection_id: Option<String>,
    #[arg(long)]
    pub country_code: Option<String>,
    /// Saved location ID, comma-separated IDs, or "none" for country-level prompts.
    #[arg(long)]
    pub location_id: Option<String>,
    #[arg(long)]
    pub language_code: Option<String>,
    #[arg(long)]
    pub brand_kind: Option<String>,
    #[command(flatten)]
    pub dates: DateArgs,
}

#[derive(Clone, Debug, Default, Args)]
pub struct DimensionListArgs {
    #[command(flatten)]
    pub filters: FilterArgs,
    #[arg(long, value_delimiter = ',')]
    pub competitors: Vec<u64>,
    #[arg(long)]
    pub include_project_brand: bool,
    /// Which slice of the resource to list (shopping, ads, owned media, Reddit).
    #[arg(long)]
    pub view: Option<String>,
    #[arg(long)]
    pub order: Option<String>,
    #[arg(long)]
    pub direction: Option<String>,
    #[arg(long)]
    pub query: Option<String>,
    /// Restrict to your own properties (shopping, ads, owned media, Reddit).
    #[arg(long)]
    pub owned: bool,
    /// Owned media provider: youtube, instagram, facebook, tiktok, linkedin, x, threads, mobile_apps, trustpilot.
    #[arg(long)]
    pub provider: Option<String>,
    /// Mobile app store: google_play or app_store.
    #[arg(long)]
    pub store: Option<String>,
    #[arg(long)]
    pub subreddit: Option<String>,
    #[arg(long)]
    pub author: Option<String>,
    /// Reddit thread status: open or archived.
    #[arg(long)]
    pub status: Option<String>,
    /// Brand name, as Reddit reports it.
    #[arg(long)]
    pub brand: Option<String>,
    /// Which brands an answer mentions (executions and sources lists).
    #[arg(long)]
    pub mention_filter: Option<String>,
    /// Whose domains an answer cites (executions list).
    #[arg(long)]
    pub citation_filter: Option<String>,
    /// Source ownership: owned, competitor or third_party (sources list).
    #[arg(long)]
    pub source_type: Option<String>,
    /// Exclude position-0 background source references and return visible inline citations only (sources list).
    #[arg(long)]
    pub inline_only: bool,
    /// Domain site classification, single or CSV (sources list).
    #[arg(long)]
    pub site_kind: Option<String>,
    /// Domain owner type, single or CSV (sources list).
    #[arg(long)]
    pub owner_type: Option<String>,
    /// Cited page type, single or CSV (sources list).
    #[arg(long)]
    pub page_kind: Option<String>,
    /// Cited page authorship, single or CSV (sources list).
    #[arg(long)]
    pub authorship: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum DimensionsCommand {
    Projects {
        #[command(subcommand)]
        command: ProjectsDimensionCommand,
    },
    Competitors {
        #[command(subcommand)]
        command: CompetitorsDimensionCommand,
    },
    Collections(DimensionListArgs),
    Tags(DimensionListArgs),
    Models(DimensionListArgs),
    Locales(DimensionListArgs),
    Sentiments(DimensionListArgs),
    Prompts(DimensionListArgs),
    Executions(DimensionListArgs),
    Sources(DimensionListArgs),
    Mentions(DimensionListArgs),
    Citations(DimensionListArgs),
    CompetitorMentions(DimensionListArgs),
    CompetitorCitations(DimensionListArgs),
    AllMentions(DimensionListArgs),
    AllCitations(DimensionListArgs),
    AgentBots,
    Shopping(DimensionListArgs),
    Ads(DimensionListArgs),
    LocalBusinesses(DimensionListArgs),
    OwnedMedia(DimensionListArgs),
    /// KPI cards, previous-period comparison, weekly series and breakdowns of one Owned Media tab.
    OwnedMediaSummary(OwnedMediaSummaryArgs),
    /// The AI answers that cited one owned-media post, video, profile or channel.
    OwnedMediaCitingPrompts(OwnedMediaCitingPromptsArgs),
    Reddit(DimensionListArgs),
    QueryFanOuts(DimensionListArgs),
}

#[derive(Clone, Debug, Args)]
pub struct OwnedMediaSummaryArgs {
    /// youtube, instagram, facebook, tiktok, linkedin, x, threads, mobile_apps, reddit, trustpilot or overview.
    #[arg(long)]
    pub provider: String,
    #[command(flatten)]
    pub filters: OwnedMediaFilterArgs,
}

#[derive(Clone, Debug, Args)]
pub struct OwnedMediaCitingPromptsArgs {
    /// youtube, instagram, facebook, tiktok, linkedin, x or threads.
    #[arg(long)]
    pub provider: String,
    /// The post or video URL (or a profile or channel URL).
    #[arg(long, conflicts_with = "profile")]
    pub url: Option<String>,
    /// A handle, a profile or channel URL, or a YouTube channel key.
    #[arg(long)]
    pub profile: Option<String>,
    #[command(flatten)]
    pub filters: OwnedMediaFilterArgs,
}

#[derive(Debug, Subcommand)]
pub enum ReputationCommand {
    List(Box<DimensionListArgs>),
    Get {
        id: u64,
        #[arg(long)]
        model: Option<String>,
        /// One brand name, or a comma-separated list.
        #[arg(long)]
        brand: Option<String>,
        #[arg(long)]
        dimension: Option<String>,
    },
    /// Start this month's report, or with --recalculate use its one manual recalculation.
    Create {
        #[arg(long)]
        recalculate: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum StudiesCommand {
    List(Box<DimensionListArgs>),
    Get {
        id: u64,
    },
    Report {
        id: u64,
        report_id: u64,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        subject: Option<String>,
        #[arg(long)]
        dimension: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum ProjectsDimensionCommand {
    List {
        /// exclude (default) leaves out pitch projects, include lists them too, only lists them alone.
        #[arg(long, value_parser = ["exclude", "include", "only"])]
        pitch: Option<String>,
    },
    Get {
        id: u64,
    },
}

#[derive(Debug, Subcommand)]
pub enum CompetitorsDimensionCommand {
    List(Box<DimensionListArgs>),
    Get { id: u64 },
}

#[derive(Clone, Debug, Default, Args)]
pub struct MetricArgs {
    #[command(flatten)]
    pub filters: FilterArgs,
    #[arg(long, value_delimiter = ',')]
    pub metrics: Vec<String>,
    #[arg(long)]
    pub granularity: Option<String>,
    #[arg(long, value_delimiter = ',')]
    pub competitors: Vec<u64>,
    /// Include the project's own series (the API default). `--include-project false` leaves it out.
    #[arg(long, num_args = 0..=1, default_missing_value = "true")]
    pub include_project: Option<bool>,
    #[arg(long)]
    pub group_by: Option<String>,
    /// Share of Voice view: over_time, current or breakdown.
    #[arg(long)]
    pub view: Option<String>,
}

#[derive(Clone, Debug, Args)]
pub struct PromptSummaryArgs {
    #[command(flatten)]
    pub metrics: MetricArgs,
    #[arg(long)]
    pub sort: Option<String>,
    #[arg(long, default_value = "desc")]
    pub sort_dir: String,
    #[arg(long)]
    pub breakdown: Option<String>,
}

#[derive(Clone, Debug, Args)]
pub struct TopSourcesArgs {
    #[command(flatten)]
    pub metrics: MetricArgs,
    #[arg(long)]
    pub sort: Option<String>,
    #[arg(long)]
    pub query: Option<String>,
    /// Tags (collections) to include at once, as a union; combines with --collection-id.
    #[arg(long, value_delimiter = ',')]
    pub collection_ids: Vec<u64>,
    /// Keep only these exact domains (comma-separated, case-insensitive).
    #[arg(long, value_delimiter = ',')]
    pub domains: Vec<String>,
    /// Filter by source type: owned, competitor, third_party, social_media, own_domain, ugc or background.
    #[arg(long)]
    pub source_type: Option<String>,
    /// Exclude position-0 background source references and count visible inline citations only.
    #[arg(long)]
    pub inline_only: bool,
    /// Domain site classification, single or CSV.
    #[arg(long)]
    pub site_kind: Option<String>,
    /// Domain owner type, single or CSV.
    #[arg(long)]
    pub owner_type: Option<String>,
}

#[derive(Clone, Debug, Args)]
pub struct LocationsMetricsArgs {
    #[command(flatten)]
    pub filters: OwnedMediaFilterArgs,
    /// Tags (collections) to include at once, as a union; combines with --collection-id.
    #[arg(long, value_delimiter = ',')]
    pub collection_ids: Vec<u64>,
}

#[derive(Clone, Debug, Args)]
pub struct AgentTrafficArgs {
    #[command(flatten)]
    pub dates: DateArgs,
    #[arg(long)]
    pub bot: Option<String>,
    #[arg(long)]
    pub company: Option<String>,
    #[arg(long)]
    pub group_by: Option<String>,
    #[arg(long)]
    pub granularity: Option<String>,
}

#[derive(Clone, Debug, Args)]
pub struct AiTrafficArgs {
    #[command(flatten)]
    pub dates: DateArgs,
    #[arg(long)]
    pub source: Option<String>,
    #[arg(long)]
    pub granularity: Option<String>,
}

#[derive(Clone, Debug, Args)]
pub struct AiModelArgs {
    #[command(flatten)]
    pub filters: FilterArgs,
    #[arg(long)]
    pub granularity: Option<String>,
    #[arg(long, value_delimiter = ',')]
    pub competitors: Vec<u64>,
    #[arg(long)]
    pub brand1: Option<u64>,
    #[arg(long)]
    pub brand2: Option<u64>,
}

#[derive(Debug, Subcommand)]
pub enum MetricsCommand {
    Timeseries(MetricArgs),
    Summary(MetricArgs),
    PromptSummary(PromptSummaryArgs),
    Sov(MetricArgs),
    TopSources(TopSourcesArgs),
    /// Per-location AI visibility metrics, country baseline delta and local leaders.
    Locations(LocationsMetricsArgs),
    AgentTraffic(AgentTrafficArgs),
    AiTraffic(AiTrafficArgs),
    AiModelSummary(AiModelArgs),
    AiModelPositions(AiModelArgs),
    AiOverviewResults(AiModelArgs),
    DeclinedAnswers(AiModelArgs),
    /// How many URLs each AI model cites per answer.
    CitationsPerAnswer(AiModelArgs),
}

#[derive(Clone, Debug, Default, Args)]
pub struct SearchConsoleArgs {
    #[command(flatten)]
    pub dates: DateArgs,
    /// Property id to read (default: the primary one), or a comma-separated list or all to combine several.
    #[arg(long)]
    pub property: Option<String>,
    #[arg(long)]
    pub dimension: Option<String>,
    #[arg(long)]
    pub granularity: Option<String>,
    #[arg(long)]
    pub sort: Option<String>,
    /// Search surface: web (default), webMultimodal, image, video, news, discover, googleNews.
    #[arg(long)]
    pub search_type: Option<String>,
    /// Performance scope: overall (default) or generativeAi (AI Overviews, AI Mode, Discover AI; since 2026-05-18).
    #[arg(long)]
    pub scope: Option<String>,
    /// final (default) counts only finalized rows; all includes the most recent days.
    #[arg(long)]
    pub data_state: Option<String>,
    /// JSON array of {dimension, operator, expression}, combined with AND.
    #[arg(long)]
    pub filters: Option<String>,
    /// Maximum breakdown rows on summary.
    #[arg(long)]
    pub limit: Option<u32>,
    /// How Google counts impressions: auto (default), byPage or byProperty.
    #[arg(long)]
    pub aggregation_type: Option<String>,
    /// Skip this many of Google's top rows (it returns 25,000 per request).
    #[arg(long)]
    pub start_row: Option<u32>,
    /// Comma-separated dimensions for rows, e.g. page,query.
    #[arg(long)]
    pub dimensions: Option<String>,
    /// Reports: smallest impressions a query needs (default 100).
    #[arg(long)]
    pub min_impressions: Option<u32>,
    /// Opportunities: best average position to include (default 4).
    #[arg(long)]
    pub min_position: Option<f64>,
    /// Opportunities: worst average position to include (default 20).
    #[arg(long)]
    pub max_position: Option<f64>,
    /// Cannibalization: smallest share of a query's impressions a page needs, 0.01 to 0.5 (default 0.1).
    #[arg(long)]
    pub min_share: Option<f64>,
    /// Decay: smallest clicks in the previous window (default 10).
    #[arg(long)]
    pub min_clicks: Option<u32>,
    /// AI visibility gaps: list only the queries no prompt of the project matches.
    #[arg(long)]
    pub unmatched_only: bool,
}

#[derive(Debug, Subcommand)]
pub enum SearchConsoleCommand {
    /// The project's connected properties, primary first: the values --property takes.
    Properties,
    Summary(SearchConsoleArgs),
    Timeseries(SearchConsoleArgs),
    Queries(SearchConsoleArgs),
    Pages(SearchConsoleArgs),
    /// Rows grouped by up to 3 dimensions (date, country, device, page, query, searchAppearance).
    Rows(SearchConsoleArgs),
    /// Queries just below the top 3, ranked by the clicks a top-3 move would add.
    Opportunities(SearchConsoleArgs),
    /// Queries several of the site's pages compete for.
    Cannibalization(SearchConsoleArgs),
    /// Pages (or queries, with --dimension query) losing clicks against the previous window.
    Decay(SearchConsoleArgs),
    /// Branded and non-branded totals, from the brand name and matching names.
    BrandSplit(SearchConsoleArgs),
    /// Top queries matched against the prompts the project tracks in AI answers.
    AiVisibilityGaps(SearchConsoleArgs),
    /// Compare Generative AI vs Classic (non-AI) Search across totals, devices, countries, sections and pages.
    AiComparison(SearchConsoleAiComparisonArgs),
    /// Google and Bing pages (or queries) matched row by row, with each engine's clicks, impressions and position.
    BingComparison(SearchConsoleBingComparisonArgs),
    /// Show connected Search Console properties and the native searchAnalytics.query JSON format.
    Schema,
    /// Run one live, read-only query in Google Search Console's native searchAnalytics.query JSON format.
    Query(SearchConsoleQueryArgs),
}

#[derive(Clone, Debug, Default, Args)]
pub struct SearchConsoleAiComparisonArgs {
    #[command(flatten)]
    pub dates: DateArgs,
    /// Property id to read (default: the primary one), or a comma-separated list or all to combine several.
    #[arg(long)]
    pub property: Option<String>,
    /// Search surface supporting generative AI: web (default), webMultimodal or discover.
    #[arg(long)]
    pub search_type: Option<String>,
    /// ISO 3166-1 alpha-3 country filter (e.g. usa, esp, gbr).
    #[arg(long)]
    pub country: Option<String>,
    /// Device filter: desktop, mobile or tablet (unsupported for discover).
    #[arg(long)]
    pub device: Option<String>,
    /// JSON array of {dimension, operator, expression}, combined with AND.
    #[arg(long)]
    pub filters: Option<String>,
    /// final (default) counts only finalized rows; all includes the most recent days.
    #[arg(long)]
    pub data_state: Option<String>,
    /// Compare headline totals against the preceding window of equal length (true or false).
    #[arg(long)]
    pub compare: Option<bool>,
    /// Page preset: all (default), gaps, zero_click, winners, gainers or losers.
    #[arg(long)]
    pub view: Option<String>,
    /// Filter pages to one top-level URL section (e.g. /blog/, /solutions/, /).
    #[arg(long)]
    pub section: Option<String>,
    /// Case-insensitive substring filter on page URL.
    #[arg(long)]
    pub search: Option<String>,
    /// Sort key for pages (ai_impressions, ai_clicks, ai_share, ai_ctr, classic_impressions, ctr_diff_pp, etc.).
    #[arg(long)]
    pub sort: Option<String>,
    /// Sort direction: asc or desc (default: desc).
    #[arg(long)]
    pub direction: Option<String>,
    /// Minimum impressions threshold for gaps and zero_click views.
    #[arg(long)]
    pub min_impressions: Option<u32>,
}

#[derive(Clone, Debug, Default, Args)]
pub struct SearchConsoleBingComparisonArgs {
    #[command(flatten)]
    pub dates: DateArgs,
    /// Property id to read (default: the primary one), or a comma-separated list or all to combine several.
    #[arg(long)]
    pub property: Option<String>,
    /// Connected Bing site URL, exactly as connected (default: the primary site).
    #[arg(long)]
    pub site: Option<String>,
    /// Compare page (default) or query rows.
    #[arg(long)]
    pub dimension: Option<String>,
    /// Rows to keep: all (default), both, google_only or bing_only.
    #[arg(long)]
    pub presence: Option<String>,
    /// Case-insensitive substring filter on the page URL or query.
    #[arg(long)]
    pub search: Option<String>,
    /// Sort key: clicks (default), google_clicks, bing_clicks, google_impressions, bing_impressions or bing_share.
    #[arg(long)]
    pub sort: Option<String>,
    /// Sort direction: asc or desc (default: desc).
    #[arg(long)]
    pub direction: Option<String>,
}

#[derive(Clone, Debug, Args)]
pub struct SearchConsoleQueryArgs {
    /// Optional single connected Search Console property id (omit for primary).
    #[arg(long)]
    pub property: Option<String>,
    #[command(flatten)]
    pub source: SearchConsoleQuerySource,
}

#[derive(Clone, Debug, Args)]
#[group(required = true, multiple = false)]
pub struct SearchConsoleQuerySource {
    /// Native Google searchAnalytics.query JSON object.
    #[arg(long)]
    pub query: Option<String>,
    /// File holding a native Google searchAnalytics.query JSON object.
    #[arg(long)]
    pub file: Option<String>,
}

#[derive(Clone, Debug, Default, Args)]
pub struct BingWebmasterArgs {
    #[command(flatten)]
    pub dates: DateArgs,
    /// Connected Bing site URL, exactly as connected (default: the primary site).
    #[arg(long)]
    pub site: Option<String>,
    /// Timeseries: day (default), week or month.
    #[arg(long)]
    pub granularity: Option<String>,
    /// Queries and pages: impressions (default), clicks, ctr, avg_impression_position or avg_click_position.
    #[arg(long)]
    pub sort: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum BingWebmasterCommand {
    /// Clicks, impressions and CTR over the range, from the daily site totals.
    Summary(BingWebmasterArgs),
    /// The daily totals bucketed by day, week or month.
    Timeseries(BingWebmasterArgs),
    /// Top Bing search queries, summed over the Bing weeks in the range.
    Queries(BingWebmasterArgs),
    /// Top landing pages, summed over the Bing weeks in the range.
    Pages(BingWebmasterArgs),
}

#[derive(Debug, Args)]
pub struct FactCheckFindingsArgs {
    /// Read a specific Fact Check run id. Omit for the latest completed run.
    #[arg(long)]
    pub run_id: Option<u64>,
    /// Only the findings of one fact sheet. Omit for the website facts.
    #[arg(long)]
    pub fact_sheet_id: Option<u64>,
    /// confirmed (default), partly_true or not_error.
    #[arg(long)]
    pub status: Option<String>,
    /// Only the answers of one AI model.
    #[arg(long)]
    pub model: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum FactCheckCommand {
    /// List on-demand Fact Check runs (most recent first) and monthly run quota.
    Runs {
        /// website or fact_sheet.
        #[arg(long)]
        mode: Option<String>,
        /// pending, processing, completed or failed.
        #[arg(long)]
        status: Option<String>,
        /// Filter runs for one fact sheet.
        #[arg(long)]
        fact_sheet_id: Option<u64>,
    },
    /// Launch an on-demand real-time Fact Check run (spends 1 monthly run).
    Launch {
        /// website (default) or fact_sheet.
        #[arg(long)]
        mode: Option<String>,
        /// Required when --mode fact_sheet.
        #[arg(long)]
        fact_sheet_id: Option<u64>,
        /// Force re-reading facts from the brand's website in website mode.
        #[arg(long)]
        refresh_facts: bool,
    },
    /// Summary of the latest completed Fact Check run (or a specific run_id / fact_sheet_id).
    Summary {
        /// Read a specific Fact Check run id. Omit for the latest completed run.
        #[arg(long)]
        run_id: Option<u64>,
        /// Only the answers of one AI model.
        #[arg(long)]
        model: Option<String>,
        /// Report on one fact sheet instead of the website facts.
        #[arg(long)]
        fact_sheet_id: Option<u64>,
    },
    /// Findings from the latest completed run (or run_id / fact_sheet_id), most serious first.
    Findings(FactCheckFindingsArgs),
    /// One finding: the truth, example answers and the cited pages that state it.
    Finding { id: u64 },
    /// The facts AI answers are checked against.
    Facts {
        /// active, conflict or off. Omit for all three.
        #[arg(long)]
        status: Option<String>,
        /// The facts of one fact sheet instead of the website facts.
        #[arg(long)]
        fact_sheet_id: Option<u64>,
    },
    /// Custom fact sheets: facts the team set for a subject, optionally scoped to one collection.
    Sheets {
        /// draft, active or archived. Omit for all three.
        #[arg(long)]
        status: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum WebAnalyticsCommand {
    /// Show the connected provider, its native query format, rules, an example, and its fields.
    Schema,
    /// Run one native query (GA4 runReport, Plausible, Matomo, HogQL, Piano or Adobe) live.
    Query(WebAnalyticsQueryArgs),
}

#[derive(Clone, Debug, Args)]
#[group(required = true, multiple = false)]
pub struct WebAnalyticsQueryArgs {
    /// The query: a JSON object, or HogQL text for PostHog.
    #[arg(long)]
    pub query: Option<String>,
    /// A file holding the query: a JSON object, or HogQL text for PostHog.
    #[arg(long)]
    pub file: Option<String>,
}

#[derive(Clone, Debug, Default, Args)]
pub struct CitationFilterArgs {
    #[command(flatten)]
    pub filters: FilterArgs,
    #[arg(long)]
    pub view: Option<String>,
    #[arg(long)]
    pub query: Option<String>,
    #[arg(long)]
    pub source_type: Option<String>,
    #[arg(long)]
    pub sentiment: Option<String>,
    #[arg(long)]
    pub content_gap: Option<String>,
}

#[derive(Debug, Args)]
pub struct CitationListArgs {
    #[command(flatten)]
    pub filters: CitationFilterArgs,
    #[arg(long)]
    pub order: Option<String>,
    #[arg(long, default_value = "desc")]
    pub direction: String,
    /// Only this group of the chosen --view: a domain, a host or a cited URL.
    #[arg(long)]
    pub key: Option<String>,
    /// Add citation_series (answers by AI model and per period) to the row. Needs --key.
    #[arg(long)]
    pub include_series: bool,
    /// Exclude position-0 background source references and keep visible inline citations only.
    #[arg(long)]
    pub inline_only: bool,
    /// Domain site classification, single or CSV.
    #[arg(long)]
    pub site_kind: Option<String>,
    /// Domain owner type, single or CSV.
    #[arg(long)]
    pub owner_type: Option<String>,
    /// Cited page type, single or CSV.
    #[arg(long)]
    pub page_kind: Option<String>,
    /// Cited page authorship, single or CSV.
    #[arg(long)]
    pub authorship: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum CitationsCommand {
    List(CitationListArgs),
    MentionsByDomain {
        #[arg(required = true, value_delimiter = ',')]
        domains: Vec<String>,
        #[command(flatten)]
        filters: FilterArgs,
    },
    Get {
        #[arg(value_parser = path_segment)]
        url_sha256: String,
        #[command(flatten)]
        filters: CitationFilterArgs,
        /// Add citation_series: the answers citing the URL by AI model and per period.
        #[arg(long)]
        include_series: bool,
    },
    Occurrences {
        #[arg(value_parser = path_segment)]
        url_sha256: String,
        #[command(flatten)]
        filters: CitationFilterArgs,
    },
    Content {
        #[arg(value_parser = path_segment)]
        url_sha256: String,
    },
}

#[derive(Debug, Args)]
pub struct AnswerListArgs {
    #[command(flatten)]
    pub filters: FilterArgs,
    #[arg(long, value_delimiter = ',')]
    pub competitors: Vec<u64>,
    #[arg(long)]
    pub query: Option<String>,
    /// mentions_you, not_mentions_you, mentions_competitor, you_and_competitor, no_brands, and so on.
    #[arg(long)]
    pub mention_filter: Option<String>,
    /// cites_you, not_cites_you, cites_competitor, you_and_competitor, cites_no_brands, and so on.
    #[arg(long)]
    pub citation_filter: Option<String>,
    /// Only answers where the model returned no result.
    #[arg(long)]
    pub no_result: bool,
}

#[derive(Debug, Subcommand)]
pub enum AnswersCommand {
    List(Box<AnswerListArgs>),
    Get {
        #[arg(value_parser = path_segment)]
        id: String,
        #[arg(long)]
        include_source_page_details: bool,
    },
}

#[derive(Debug, Args)]
pub struct SentimentListArgs {
    #[command(flatten)]
    pub filters: FilterArgs,
    #[arg(long)]
    pub competitor_id: Option<u64>,
    #[arg(long)]
    pub brand_only: bool,
    #[arg(long)]
    pub analysis: Option<String>,
}

#[derive(Debug, Args)]
pub struct SentimentBreakdownArgs {
    #[command(flatten)]
    pub dates: DateArgs,
    #[arg(long)]
    pub model: Option<String>,
    /// One collection/tag ID, or a comma-separated list.
    #[arg(long)]
    pub collection_id: Option<String>,
    #[arg(long)]
    pub country_code: Option<String>,
    /// Saved location ID, comma-separated IDs, or "none" for country-level prompts.
    #[arg(long)]
    pub location_id: Option<String>,
    #[arg(long)]
    pub language_code: Option<String>,
    #[arg(long)]
    pub brand_kind: Option<String>,
    #[arg(long)]
    pub analysis: Option<String>,
    #[arg(long)]
    pub topic: Option<String>,
    #[arg(long)]
    pub query: Option<String>,
    /// Empty for your own brand, `all` for every brand, or a competitor id.
    #[arg(long)]
    pub brand: Option<String>,
    /// mentions, name, positive, negative, neutral or net_score.
    #[arg(long)]
    pub sort: Option<String>,
    /// desc or asc.
    #[arg(long)]
    pub sort_dir: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum SentimentsCommand {
    List(SentimentListArgs),
    /// The Sentiment page's Topics table.
    Topics(SentimentBreakdownArgs),
    /// The Sentiment page's Tags table.
    Tags(SentimentBreakdownArgs),
}

#[derive(Debug, Subcommand)]
pub enum RecommendationsCommand {
    List {
        #[arg(long)]
        recommendation_type: Option<String>,
        #[arg(long)]
        status: Option<String>,
    },
    Get {
        id: u64,
        #[arg(long)]
        item_status: Option<String>,
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        resolve_source_refs: bool,
    },
    Launch {
        #[arg(long, default_value = "ai_visibility")]
        recommendation_type: String,
    },
    /// Mark an item completed, archive it, or move it back to active.
    UpdateItem {
        id: u64,
        item_id: u64,
        /// completed, archived or active.
        #[arg(long)]
        status: String,
        /// With --status archived: not_relevant, too_complex or competitor.
        #[arg(long)]
        reason: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum CustomReportsCommand {
    List,
    /// The report's configuration and the data of every widget.
    Get {
        id: u64,
    },
    /// Email the report to its recipients now.
    Send {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum IntelligenceTasksCommand {
    List {
        #[arg(long)]
        task_type: Option<String>,
        /// Keep only tasks in this status. Discarded tasks are never listed.
        #[arg(long)]
        status: Option<String>,
        /// List the archived tasks instead.
        #[arg(long)]
        archived: bool,
    },
    Get {
        #[arg(value_parser = path_segment)]
        id: String,
    },
    /// Have the AI write a task (--task-type), or save a document with your own
    /// text (--markdown-file) or a copy of another task (--duplicate-of).
    Create(IntelligenceTaskCreateArgs),
    /// Edit the generated text, rename the task, record where it was published, or archive it and bring it back.
    Update {
        #[arg(value_parser = path_segment)]
        id: String,
        /// JSON object of dotted result_data paths to replacement text.
        #[arg(long, required_unless_present_any = ["title", "archived", "published_url", "published_on"])]
        edits: Option<String>,
        /// result_version of the task as last read; a task regenerated since refuses the edit.
        #[arg(long)]
        result_version: Option<String>,
        /// New name of the task.
        #[arg(long)]
        title: Option<String>,
        /// true archives the task, false brings an archived one back.
        #[arg(long)]
        archived: Option<bool>,
        /// Address of the published page to track citations for; empty string stops tracking.
        #[arg(long)]
        published_url: Option<String>,
        /// Publication date (YYYY-MM-DD); defaults to today for a new URL.
        #[arg(long)]
        published_on: Option<String>,
    },
    /// Show the document of a task block by block, with ids and a revision, to edit it.
    Document {
        #[arg(value_parser = path_segment)]
        id: String,
        /// Number of a saved version to read instead of the current text.
        #[arg(long)]
        version_number: Option<u64>,
        /// Also list the saved versions.
        #[arg(long)]
        versions: bool,
    },
    /// Edit the document of a task.
    EditDocument(IntelligenceDocumentEditArgs),
    /// Have the AI write a task again; uses one task of the monthly quota.
    Regenerate {
        #[arg(value_parser = path_segment)]
        id: String,
        /// New instructions for the task.
        #[arg(long)]
        instructions: Option<String>,
        #[arg(long)]
        existing_content: Option<String>,
        #[arg(long)]
        existing_content_url: Option<String>,
    },
    /// Delete a task for good, with its document and versions.
    Delete {
        #[arg(value_parser = path_segment)]
        id: String,
        #[arg(long)]
        yes: bool,
    },
    Revert {
        #[arg(value_parser = path_segment)]
        id: String,
    },
    /// Send a completed article or content update to the connected WordPress site as a new draft.
    SendToCms {
        #[arg(value_parser = path_segment)]
        id: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum CmsCommand {
    /// List the posts or pages of the project's connected WordPress site.
    List {
        /// post or page.
        #[arg(long = "type")]
        content_type: Option<String>,
        /// publish, future, draft, pending, private or any.
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        search: Option<String>,
    },
    /// Read one post or page of the connected WordPress site, with sanitized content.
    Get {
        id: u64,
        /// post or page.
        #[arg(long = "type")]
        content_type: Option<String>,
    },
}

#[derive(Debug, Args)]
pub struct IntelligenceDocumentEditArgs {
    #[arg(value_parser = path_segment)]
    pub id: String,
    /// revision as last read; the edit is refused if what it changes has changed since.
    #[arg(long)]
    pub revision: Option<String>,
    /// Markdown file with the whole new text, title included.
    #[arg(long, conflicts_with = "changes_file")]
    pub markdown_file: Option<String>,
    /// JSON file with an array of block changes: op (replace, insert or delete), id, after and markdown.
    #[arg(long)]
    pub changes_file: Option<String>,
    #[arg(long)]
    pub seo_title: Option<String>,
    #[arg(long)]
    pub seo_description: Option<String>,
    /// Number of the saved version to put back.
    #[arg(long)]
    pub restore_version: Option<u64>,
    /// Name for the version this edit leaves, or for the one in --version-number.
    #[arg(long)]
    pub version_name: Option<String>,
    #[arg(long)]
    pub version_number: Option<u64>,
}

#[derive(Debug, Args)]
pub struct IntelligenceTaskCreateArgs {
    #[arg(long, required_unless_present_any = ["markdown_file", "duplicate_of"])]
    pub task_type: Option<String>,
    /// Markdown file with the text of the document, title included.
    #[arg(long)]
    pub markdown_file: Option<String>,
    /// ID of the task to copy.
    #[arg(long, conflicts_with = "markdown_file")]
    pub duplicate_of: Option<String>,
    /// With --markdown-file or --duplicate-of: name of the task (default: the first heading).
    #[arg(long)]
    pub title: Option<String>,
    #[arg(long)]
    pub seo_title: Option<String>,
    #[arg(long)]
    pub seo_description: Option<String>,
    #[arg(long)]
    pub prompt_id: Option<u64>,
    #[arg(long)]
    pub custom_topic: Option<String>,
    #[arg(long)]
    pub instructions: Option<String>,
    #[arg(long)]
    pub output_language_code: Option<String>,
    #[arg(long)]
    pub existing_content: Option<String>,
    #[arg(long)]
    pub existing_content_url: Option<String>,
    /// product_listing only: the store product as a JSON object (title required).
    #[arg(long)]
    pub product: Option<String>,
    /// product_listing only: comma-separated project prompt ids the copy should answer.
    #[arg(long, value_delimiter = ',')]
    pub prompt_ids: Vec<u64>,
}

#[derive(Debug, Subcommand)]
pub enum PromptsCommand {
    Create(PromptCreateArgs),
    /// Import up to 500 prompts from a JSON file: an array of rows, each with a
    /// prompt and optional country_code, language_code and tags.
    Import {
        #[arg(long)]
        rows_file: String,
    },
    AssignTags(PromptAssignTagsArgs),
    /// Detach tags from prompts; the tags and the prompts are kept.
    RemoveTags(PromptRemoveTagsArgs),
    /// Start a prompt suggestion run; its ideas land in the suggestion queue.
    Generate(PromptGenerateArgs),
    /// Show a suggestion run started with `prompts generate`.
    Generation {
        #[arg(value_parser = path_segment)]
        id: String,
    },
    /// The suggestion queue: list, accept into tracked prompts, or reject.
    Suggestions {
        #[command(subcommand)]
        command: PromptSuggestionsCommand,
    },
    /// Set a prompt's search intent and/or brand focus by hand.
    Update {
        id: u64,
        /// informational, navigational, commercial or transactional.
        #[arg(long)]
        prompt_type: Option<String>,
        /// brand, brand_other or non_brand.
        #[arg(long)]
        brand_kind: Option<String>,
    },
    Delete {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Debug, Args)]
pub struct PromptCreateArgs {
    #[arg(required = true)]
    pub prompts: Vec<String>,
    #[arg(long)]
    pub country_code: String,
    #[arg(long)]
    pub language_code: String,
    /// Optional saved location IDs (same country code) to create prompts for.
    #[arg(long, value_delimiter = ',')]
    pub location_ids: Vec<u64>,
    /// When --location-ids is given, also create the country-level prompt (default true).
    #[arg(long)]
    pub include_country: Option<bool>,
}

#[derive(Debug, Subcommand)]
pub enum LocationsCommand {
    /// List saved tracking locations for a project.
    List {
        #[arg(long)]
        country_code: Option<String>,
    },
    /// Look up candidate places by name without saving them.
    Lookup {
        #[arg(long)]
        query: String,
        #[arg(long)]
        country_code: Option<String>,
    },
    /// Save a tracking location from coordinates and kind, or from an unambiguous query.
    Create(LocationCreateArgs),
    /// Rename a saved tracking location (label only).
    Update {
        id: u64,
        #[arg(long)]
        label: String,
    },
    /// Discard a saved tracking location.
    Delete {
        id: u64,
        /// Also delete tracked prompts attached to this location.
        #[arg(long)]
        delete_prompts: bool,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Debug, Args)]
pub struct LocationCreateArgs {
    #[arg(long)]
    pub query: Option<String>,
    #[arg(long)]
    pub label: Option<String>,
    /// city, neighborhood or point.
    #[arg(long)]
    pub kind: Option<String>,
    #[arg(long, allow_hyphen_values = true)]
    pub latitude: Option<f64>,
    #[arg(long, allow_hyphen_values = true)]
    pub longitude: Option<f64>,
    #[arg(long)]
    pub country_code: Option<String>,
    #[arg(long)]
    pub region: Option<String>,
    #[arg(long)]
    pub city: Option<String>,
    #[arg(long)]
    pub district: Option<String>,
    #[arg(long)]
    pub postal_code: Option<String>,
    #[arg(long)]
    pub timezone: Option<String>,
}

#[derive(Debug, Args)]
pub struct PromptRemoveTagsArgs {
    #[arg(long, required = true, value_delimiter = ',')]
    pub prompt_ids: Vec<u64>,
    #[arg(long, value_delimiter = ',')]
    pub tag_ids: Vec<u64>,
    #[arg(long, value_delimiter = ',')]
    pub tag_names: Vec<String>,
}

#[derive(Debug, Args)]
pub struct PromptGenerateArgs {
    /// website, keyword, topic, reddit, paa, reputational, translate or search_console.
    #[arg(long)]
    pub source: String,
    #[arg(long)]
    pub query: Option<String>,
    #[arg(long)]
    pub count: Option<u32>,
    #[arg(long)]
    pub country_code: Option<String>,
    #[arg(long)]
    pub language_code: Option<String>,
    #[arg(long)]
    pub competitor_id: Option<u64>,
    /// reddit only: topic or brand.
    #[arg(long)]
    pub search_type: Option<String>,
    /// paa only: up to 5 comma-separated keywords.
    #[arg(long, value_delimiter = ',')]
    pub keywords: Vec<String>,
    /// translate only: the locale of the prompts to translate.
    #[arg(long)]
    pub source_country_code: Option<String>,
    #[arg(long)]
    pub source_language_code: Option<String>,
    /// search_console only: the property id to read (default: the primary one).
    #[arg(long)]
    pub property: Option<String>,
    #[arg(long)]
    pub min_words: Option<u32>,
    #[arg(long)]
    pub all_countries: bool,
}

#[derive(Debug, Subcommand)]
pub enum PromptSuggestionsCommand {
    List {
        #[arg(long)]
        source: Option<String>,
        /// pending (default), accepted, rejected or all.
        #[arg(long)]
        status: Option<String>,
    },
    Accept {
        #[arg(required = true, value_delimiter = ',')]
        ids: Vec<u64>,
        /// Tag the new prompts with one existing tag.
        #[arg(long, value_delimiter = ',')]
        tag_ids: Vec<u64>,
        /// Tag the new prompts with one tag by name.
        #[arg(long, value_delimiter = ',')]
        tag_names: Vec<String>,
        #[arg(long)]
        create_missing: bool,
    },
    Reject {
        #[arg(required = true, value_delimiter = ',')]
        ids: Vec<u64>,
    },
}

#[derive(Debug, Args)]
pub struct PromptAssignTagsArgs {
    #[arg(long, required = true, value_delimiter = ',')]
    pub prompt_ids: Vec<u64>,
    #[arg(long, value_delimiter = ',')]
    pub tag_ids: Vec<u64>,
    #[arg(long, value_delimiter = ',')]
    pub tag_names: Vec<String>,
    #[arg(long)]
    pub create_missing: bool,
}

#[derive(Debug, Subcommand)]
pub enum CompetitorsCommand {
    /// The Competitors page's suggestions: proposed brands, or cited domains not tracked yet.
    Suggestions {
        /// brands (default) or citations.
        #[arg(long)]
        basis: Option<String>,
        #[arg(long)]
        query: Option<String>,
    },
    /// Newly published pages from the project's competitors, with AI citation counts and monitoring status.
    Content {
        /// Days to look back (1 to 90, default 30).
        #[arg(long)]
        range: Option<u32>,
        /// Start date (YYYY-MM-DD).
        #[arg(long)]
        from: Option<String>,
        /// End date (YYYY-MM-DD).
        #[arg(long)]
        to: Option<String>,
        /// Filter to one tracked competitor id.
        #[arg(long)]
        competitor_id: Option<u64>,
        /// true: only cited pages; false: only uncited pages.
        #[arg(long)]
        cited: Option<bool>,
    },
    Create(CompetitorCreateArgs),
    Update(CompetitorUpdateArgs),
    Delete {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Debug, Args)]
pub struct CompetitorCreateArgs {
    #[arg(long)]
    pub brand_name: String,
    #[arg(long)]
    pub domain: String,
    #[arg(long, value_delimiter = ',')]
    pub matching_names: Vec<String>,
}

#[derive(Debug, Args)]
pub struct CompetitorUpdateArgs {
    pub id: u64,
    #[arg(long)]
    pub brand_name: Option<String>,
    #[arg(long, value_delimiter = ',')]
    pub matching_names: Vec<String>,
    #[arg(long)]
    pub color: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum ProjectsCommand {
    Create(ProjectCreateArgs),
    Update(ProjectUpdateArgs),
    /// Delete a project and all of its data. This cannot be undone.
    Delete {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
    DraftStart(ProjectDraftStartArgs),
    DraftGet {
        #[arg(value_parser = path_segment)]
        id: String,
        #[arg(long)]
        include_suggestions: bool,
    },
    DraftStep {
        #[arg(value_parser = path_segment)]
        id: String,
        #[arg(long)]
        step: String,
        #[arg(long)]
        payload: String,
    },
    DraftFinalize {
        #[arg(value_parser = path_segment)]
        id: String,
        #[arg(long)]
        defer_execution: bool,
    },
    /// Show the owned-media profiles a project claims, per platform.
    OwnedMedia {
        id: u64,
    },
    /// Set or clear owned-media profiles from a JSON object (only the fields sent change).
    OwnedMediaUpdate {
        id: u64,
        /// JSON object, e.g. {"instagram_profile_url":"https://www.instagram.com/acme/","reddit_subreddits":["acme"]}.
        #[arg(long)]
        payload: String,
    },
}

#[derive(Debug, Args)]
pub struct ProjectCreateArgs {
    #[arg(long)]
    pub website_url: String,
    #[arg(long)]
    pub name: String,
    #[arg(long)]
    pub main_country: String,
    #[arg(long)]
    pub main_language: String,
    #[arg(long)]
    pub brand_name: Option<String>,
    #[arg(long)]
    pub description: Option<String>,
    #[arg(long, value_delimiter = ',')]
    pub industry: Vec<String>,
    #[arg(long, value_delimiter = ',')]
    pub matching_names: Vec<String>,
    #[arg(long, value_delimiter = ',')]
    pub prompts: Vec<String>,
    #[arg(long, value_delimiter = ',')]
    pub competitors: Vec<String>,
    #[arg(long)]
    pub business_model: Option<String>,
    #[arg(long)]
    pub target_audience: Option<String>,
    #[arg(long)]
    pub brand_voice: Option<String>,
    #[arg(long)]
    pub goals: Option<String>,
    #[arg(long, value_delimiter = ',')]
    pub primary_products: Vec<String>,
    #[arg(long)]
    pub external_identifier: Option<String>,
    #[arg(long)]
    pub defer_execution: bool,
    /// Create a pitch project: a one-off snapshot for a prospect that runs its prompts (1 to 100) once, takes no project slot and is deleted after 90 days unless converted. Uses one of the month's pitch projects.
    #[arg(long, conflicts_with = "defer_execution")]
    pub pitch: bool,
}

#[derive(Debug, Args)]
pub struct ProjectUpdateArgs {
    pub id: u64,
    #[arg(long)]
    pub brand_name: Option<String>,
    #[arg(long)]
    pub description: Option<String>,
    #[arg(long)]
    pub industry: Option<String>,
    #[arg(long)]
    pub business_model: Option<String>,
    #[arg(long)]
    pub target_audience: Option<String>,
    #[arg(long)]
    pub brand_voice: Option<String>,
    #[arg(long)]
    pub goals: Option<String>,
    #[arg(long, value_delimiter = ',')]
    pub primary_products: Vec<String>,
    #[arg(long, value_delimiter = ',')]
    pub matching_names: Vec<String>,
    /// Full replacement list of the other domains the brand owns (account owner only).
    #[arg(
        long,
        value_delimiter = ',',
        conflicts_with = "clear_additional_owned_domains"
    )]
    pub additional_owned_domains: Vec<String>,
    /// Remove every additional owned domain (sends an empty list).
    #[arg(long)]
    pub clear_additional_owned_domains: bool,
    /// The most prompts this project can hold, from 1 to 2147483647 (account owner, or a co-owner with Projects update). A limit below the current count deletes no prompt; the account's plan allowance still applies.
    #[arg(
        long,
        value_parser = clap::value_parser!(u32).range(1..=2_147_483_647),
        conflicts_with = "clear_prompt_limit"
    )]
    pub prompt_limit: Option<u32>,
    /// Remove the project's own prompt limit (sends null); the account's plan allowance still applies.
    #[arg(long)]
    pub clear_prompt_limit: bool,
    /// Convert a pitch project into a tracked project (sends pitch false, on its own). It cannot be undone.
    #[arg(long)]
    pub convert_pitch: bool,
}

#[derive(Debug, Args)]
pub struct ProjectDraftStartArgs {
    #[arg(long)]
    pub website_url: String,
    #[arg(long)]
    pub main_country: String,
    #[arg(long)]
    pub main_language: String,
    #[arg(long)]
    pub no_suggest: bool,
}

#[derive(Debug, Subcommand)]
pub enum CollectionsCommand {
    Create(CollectionCreateArgs),
    Update(CollectionUpdateArgs),
    Delete {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Debug, Args)]
pub struct CollectionCreateArgs {
    #[arg(long)]
    pub name: String,
    #[arg(long)]
    pub description: Option<String>,
    #[arg(long, value_delimiter = ',')]
    pub prompt_ids: Vec<u64>,
}

#[derive(Debug, Args)]
pub struct CollectionUpdateArgs {
    pub id: u64,
    #[arg(long)]
    pub name: Option<String>,
    #[arg(long)]
    pub description: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum AnnotationsCommand {
    List(AnnotationListArgs),
    Create(AnnotationWriteArgs),
    Update(AnnotationUpdateArgs),
    Delete {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Debug, Args)]
pub struct AnnotationListArgs {
    #[arg(long)]
    pub from: Option<String>,
    #[arg(long)]
    pub to: Option<String>,
    #[arg(long)]
    pub category_id: Option<u64>,
}

#[derive(Debug, Args)]
pub struct AnnotationWriteArgs {
    #[arg(long)]
    pub title: String,
    #[arg(long)]
    pub description: Option<String>,
    #[arg(long)]
    pub color: Option<String>,
    #[arg(long)]
    pub date: Option<String>,
    #[arg(long)]
    pub category_id: Option<u64>,
}

#[derive(Debug, Args)]
pub struct AnnotationUpdateArgs {
    pub id: u64,
    #[arg(long)]
    pub title: Option<String>,
    #[arg(long)]
    pub description: Option<String>,
    #[arg(long)]
    pub color: Option<String>,
    #[arg(long)]
    pub date: Option<String>,
    #[arg(long)]
    pub category_id: Option<u64>,
}

#[derive(Debug, Subcommand)]
pub enum UrlListsCommand {
    /// List the project's URL lists with their citation numbers in the window.
    List(UrlListFilterArgs),
    /// Show one URL list: its summary, status counts, and a page of its entries.
    Get(Box<UrlListGetArgs>),
    /// Create a URL list, with its first entries when given.
    Create(UrlListCreateArgs),
    /// Change a URL list's name, description, or currency.
    Update(UrlListUpdateArgs),
    /// Delete a URL list and its entries; citation data is kept.
    Delete {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
    /// Add entries; one the list already holds takes the added_on, cost, and channel sent.
    AddEntries(UrlListEntriesAddArgs),
    /// Remove entries by id or by value as the list shows it.
    RemoveEntries(UrlListEntriesRemoveArgs),
}

/// The filters the URL list endpoints read: no prompt type.
#[derive(Clone, Debug, Default, Args)]
pub struct UrlListFilterArgs {
    #[arg(long)]
    pub model: Option<String>,
    /// One collection/tag ID, or a comma-separated list.
    #[arg(long)]
    pub collection_id: Option<String>,
    #[arg(long)]
    pub country_code: Option<String>,
    /// Saved location ID, comma-separated IDs, or "none" for country-level prompts.
    #[arg(long)]
    pub location_id: Option<String>,
    #[arg(long)]
    pub language_code: Option<String>,
    #[arg(long)]
    pub prompt: Option<u64>,
    #[arg(long)]
    pub brand_kind: Option<String>,
    #[command(flatten)]
    pub dates: DateArgs,
}

#[derive(Debug, Args)]
pub struct UrlListGetArgs {
    pub id: u64,
    /// Only entries with this status: cited, lost or not_cited.
    #[arg(long)]
    pub status: Option<String>,
    /// value, status, added_on, first_cited_at, days_to_cite, citations (default), avg_position, cost or channel.
    #[arg(long)]
    pub order: Option<String>,
    /// desc (default) or asc.
    #[arg(long)]
    pub direction: Option<String>,
    #[command(flatten)]
    pub filters: UrlListFilterArgs,
}

/// Entries to write, from repeated --entry flags, a JSON file, or both.
#[derive(Debug, Args)]
pub struct UrlListEntryArgs {
    /// An exact URL, a "host/path/*" prefix, or a domain. Repeat the flag for several.
    #[arg(long = "entry", value_name = "VALUE")]
    pub values: Vec<String>,
    /// A JSON file holding an array of entries: strings, or objects with value, match_type, added_on, cost, and channel.
    #[arg(long)]
    pub entries_file: Option<String>,
    /// url, prefix or domain: how to read every entry without its own match_type (default: detected per value).
    #[arg(long)]
    pub match_type: Option<String>,
}

#[derive(Debug, Args)]
pub struct UrlListCreateArgs {
    #[arg(long)]
    pub name: String,
    #[arg(long)]
    pub description: Option<String>,
    /// USD (default), EUR or GBP: the currency of the entry costs.
    #[arg(long)]
    pub currency: Option<String>,
    #[command(flatten)]
    pub entries: UrlListEntryArgs,
}

#[derive(Debug, Args)]
pub struct UrlListUpdateArgs {
    pub id: u64,
    #[arg(long)]
    pub name: Option<String>,
    #[arg(long)]
    pub description: Option<String>,
    /// USD, EUR or GBP.
    #[arg(long)]
    pub currency: Option<String>,
}

#[derive(Debug, Args)]
pub struct UrlListEntriesAddArgs {
    pub id: u64,
    #[command(flatten)]
    pub entries: UrlListEntryArgs,
}

#[derive(Debug, Args)]
pub struct UrlListEntriesRemoveArgs {
    pub id: u64,
    /// Comma-separated entry ids, as `url-lists get` shows them.
    #[arg(long, value_delimiter = ',')]
    pub entry_ids: Vec<u64>,
    /// An entry value as the list shows it, such as acme.com/blog/*. Repeat the flag for several.
    #[arg(long = "value", value_name = "VALUE")]
    pub values: Vec<String>,
    #[arg(long)]
    pub yes: bool,
}

#[derive(Debug, Subcommand)]
pub enum ReportsCommand {
    TechnicalGeo {
        #[arg(long)]
        url: String,
        #[arg(long)]
        country_code: Option<String>,
        #[arg(long)]
        output_language_code: Option<String>,
    },
    TechnicalGeoList {
        #[arg(long)]
        report_type: String,
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        batch_id: Option<u64>,
    },
    TechnicalGeoGet {
        id: u64,
        #[arg(long)]
        report_type: String,
    },
    TechnicalGeoUpdateContent {
        id: u64,
        #[arg(long)]
        report_type: String,
        /// result_data.content_version of the report as last read.
        #[arg(long)]
        content_version: String,
        /// JSON object mapping llms_txt and/or llms_full_txt to the full replacement text.
        #[arg(long)]
        edits: String,
    },
    TechnicalGeoRevertContent {
        id: u64,
        #[arg(long)]
        report_type: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum GeoAuditsCommand {
    /// List the project's audits, most recently updated first.
    List {
        /// agent_readiness, robots_txt, crawlability, schema, content_readiness, discoverability or site_structure.
        #[arg(long)]
        audit_type: Option<String>,
        /// active, paused or archived (archived audits are only listed when asked for).
        #[arg(long)]
        status: Option<String>,
        /// once, weekly or monthly.
        #[arg(long)]
        cadence: Option<String>,
    },
    Get {
        #[arg(value_parser = path_segment)]
        id: String,
    },
    /// Create one audit per audit type (content_readiness, discoverability) for a page URL and start its first run.
    Create(GeoAuditCreateArgs),
    /// Change an audit's cadence, schedule, email alerts, or status.
    Update(GeoAuditUpdateArgs),
    /// Archive an audit; creating it again restores it with its history.
    Delete {
        #[arg(value_parser = path_segment)]
        id: String,
        #[arg(long)]
        yes: bool,
    },
    /// Compare two runs check by check (defaults to the latest run against the previous one).
    Compare {
        #[arg(value_parser = path_segment)]
        id: String,
        #[arg(long)]
        from_run: Option<u64>,
        #[arg(long)]
        to_run: Option<u64>,
    },
    /// List, start, and inspect an audit's runs and their findings.
    Runs {
        #[command(subcommand)]
        command: GeoAuditRunsCommand,
    },
    /// List an audit's issues, and accept or reopen one.
    Issues {
        #[command(subcommand)]
        command: GeoAuditIssuesCommand,
    },
    /// List the alerts the project's audits raised, newest first.
    Alerts {
        #[arg(long)]
        audit_id: Option<String>,
    },
}

#[derive(Debug, Args)]
pub struct GeoAuditCreateArgs {
    /// The page URL to audit.
    #[arg(long)]
    pub target: String,
    /// Comma-separated audit types; each becomes its own audit.
    #[arg(long, required = true, value_delimiter = ',')]
    pub audit_types: Vec<String>,
    /// once (default); weekly and monthly are refused.
    #[arg(long)]
    pub cadence: Option<String>,
}

#[derive(Debug, Args)]
pub struct GeoAuditUpdateArgs {
    #[arg(value_parser = path_segment)]
    pub id: String,
    /// once; weekly and monthly are refused.
    #[arg(long)]
    pub cadence: Option<String>,
    /// Weekly: 0 (Sunday) to 6. Monthly: 1 to 28.
    #[arg(long)]
    pub schedule_day: Option<u8>,
    /// Hour of the day, 0 to 23, in the audit time zone.
    #[arg(long)]
    pub schedule_hour: Option<u8>,
    /// active resumes scheduled runs, paused stops them, archived is the same as delete.
    #[arg(long)]
    pub status: Option<String>,
    #[arg(long)]
    pub email_alerts: Option<bool>,
}

#[derive(Debug, Subcommand)]
pub enum GeoAuditRunsCommand {
    /// List an audit's runs, newest first.
    List {
        #[arg(value_parser = path_segment)]
        geo_audit_id: String,
    },
    /// Start a manual run (6 per audit per hour, 200 per account per day).
    Start {
        #[arg(value_parser = path_segment)]
        geo_audit_id: String,
    },
    /// Show one run with its score, metrics, and full result.
    Get {
        #[arg(value_parser = path_segment)]
        geo_audit_id: String,
        sequence: u64,
    },
    /// List the findings of one run, most severe first.
    Findings {
        #[arg(value_parser = path_segment)]
        geo_audit_id: String,
        sequence: u64,
    },
}

#[derive(Debug, Subcommand)]
pub enum GeoAuditIssuesCommand {
    List {
        #[arg(value_parser = path_segment)]
        geo_audit_id: String,
        /// open (open and not accepted), accepted, fixed or gone; default all.
        #[arg(long)]
        state: Option<String>,
    },
    /// Accept an issue (true) or reopen it (false).
    Update {
        #[arg(value_parser = path_segment)]
        geo_audit_id: String,
        id: u64,
        #[arg(long, action = clap::ArgAction::Set)]
        accepted: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum AgentReadinessCommand {
    /// Get the latest 5-level Agent Readiness snapshot for a project.
    Get {
        /// Include the full list of checks (default: true).
        #[arg(long, action = clap::ArgAction::Set)]
        include_checks: Option<bool>,
        /// Filter checks to one readiness level (1 to 5).
        #[arg(long)]
        level: Option<u8>,
        /// Filter checks by status: pass, warn, fail or info.
        #[arg(long)]
        status: Option<String>,
    },
    /// Queue an on-demand Agent Readiness scan for the project domain.
    Scan,
    /// List sampled and ad-hoc Agent Readiness page checks.
    Pages {
        /// Filter by source: home, cited, crawler, sitemap or manual.
        #[arg(long)]
        source: Option<String>,
        /// Filter by status: queued, running, completed or failed.
        #[arg(long)]
        status: Option<String>,
    },
    /// Queue an ad-hoc Agent Readiness check for a single public URL.
    CheckUrl {
        #[arg(long)]
        url: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum AgentSimulationsCommand {
    /// List synthetic Agent Simulation runs for a project.
    List {
        /// Filter by status: queued, running, completed, failed or canceled.
        #[arg(long)]
        status: Option<String>,
        /// Filter by outcome: succeeded, blocked, failed, timeout, budget_exceeded or canceled.
        #[arg(long)]
        outcome: Option<String>,
        /// Filter by model tier: fast, standard or frontier.
        #[arg(long)]
        agent_profile: Option<String>,
    },
    /// Get a single Agent Simulation run and its step-by-step trace.
    Get {
        /// Simulation run public ID.
        id: String,
    },
    /// Launch a synthetic Agent Simulation run (spends monthly simulation credits).
    Run {
        /// Task goal for the simulated agent to accomplish.
        #[arg(long)]
        goal_prompt: String,
        /// Starting public URL (defaults to the project website URL).
        #[arg(long)]
        target_url: Option<String>,
        /// Model tier: fast (1 cr), standard (5 cr), or frontier (20 cr).
        #[arg(long)]
        agent_profile: Option<String>,
        /// Execution mode: browser or fetch.
        #[arg(long)]
        access_mode: Option<String>,
        /// Framing mode: branded or non_branded.
        #[arg(long)]
        mode: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum StoreCommand {
    /// Show whether the account can use a store app and which project a store domain maps to.
    Connection {
        #[arg(long)]
        domain: String,
        #[arg(long, default_value = "shopify")]
        platform: String,
    },
    /// Read the AI-referred orders a store app pushed for the project.
    Orders {
        #[arg(long, default_value = "shopify")]
        platform: String,
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        to: Option<String>,
    },
    /// Replace the AI-referred orders of a window from a JSON file (platform, currency, from, to, days).
    PushOrders {
        #[arg(long)]
        file: String,
    },
    /// List, generate, accept, and reject buyer prompt suggestions from catalog products.
    Suggestions {
        #[command(subcommand)]
        command: StoreSuggestionsCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum StoreSuggestionsCommand {
    List {
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        product_external_id: Option<String>,
    },
    /// Generate suggestions from a JSON file holding an array of up to 20 products.
    Create {
        #[arg(long)]
        products_file: String,
        #[arg(long, default_value = "shopify")]
        platform: String,
        #[arg(long)]
        country_code: Option<String>,
        #[arg(long)]
        language_code: Option<String>,
    },
    Accept {
        #[arg(required = true, value_delimiter = ',')]
        ids: Vec<u64>,
    },
    Reject {
        #[arg(required = true, value_delimiter = ',')]
        ids: Vec<u64>,
    },
}

#[derive(Debug, Subcommand)]
pub enum TeamCommand {
    /// List the account owner and the members who joined.
    Members,
    /// List pending invitations.
    Invitations,
    /// Invite someone by email; they receive the invitation email.
    Invite(TeamInviteArgs),
    /// Revoke a pending invitation.
    Revoke {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
    /// Remove a member from the team.
    Remove {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Debug, Args)]
pub struct TeamInviteArgs {
    pub email: String,
    /// Projects the member can access (or pass --all-projects).
    #[arg(long, value_delimiter = ',', conflicts_with = "all_projects")]
    pub project_ids: Vec<u64>,
    #[arg(long)]
    pub all_projects: bool,
    /// full_access (default), view_only, custom or account_role.
    #[arg(long)]
    pub permission_role: Option<String>,
    /// With --permission-role account_role.
    #[arg(long)]
    pub account_role_id: Option<u64>,
    /// With --permission-role custom: a JSON object of feature key to verbs.
    #[arg(long)]
    pub permissions: Option<String>,
    /// Make the member a co-owner (account owner only).
    #[arg(long)]
    pub account_admin: bool,
    /// Give the member access to Billing and Plans (account owner only).
    #[arg(long)]
    pub billing_access: bool,
}

#[derive(Debug, Subcommand)]
pub enum ApiKeysCommand {
    /// List your API keys, newest first, revoked and expired ones included. Never shows a secret.
    List,
    /// Create a key limited to some of your projects. Its token is printed only once.
    Create(ApiKeyCreateArgs),
    /// Revoke an API key; it stops working immediately.
    Revoke {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Debug, Args)]
pub struct ApiKeyCreateArgs {
    /// A label for the key, for example the customer it is for.
    #[arg(long)]
    pub name: String,
    /// Projects the key is limited to, at least one.
    #[arg(long, value_delimiter = ',', required = true)]
    pub project_ids: Vec<u64>,
    /// read (default) or read_write.
    #[arg(long, value_parser = ["read", "read_write"])]
    pub scope: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum WebhooksCommand {
    List,
    Create {
        #[arg(long)]
        event_type: String,
        #[arg(long)]
        target_url: String,
    },
    Delete {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
    Sample {
        #[arg(value_parser = path_segment)]
        event_type: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum OnDemandCommand {
    /// Show the account's current-month On-Demand credit balance and model catalog.
    Credits,
    /// List On-Demand API batches, newest first.
    List {
        #[arg(long)]
        status: Option<String>,
    },
    /// Create a new On-Demand API execution batch.
    Create(OnDemandCreateArgs),
    /// Get status and credit accounting for one On-Demand batch.
    Get { id: u64 },
    /// Get paginated results for one On-Demand batch.
    Results {
        id: u64,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        status: Option<String>,
    },
}

#[derive(Debug, Args)]
pub struct OnDemandCreateArgs {
    /// Prompt text to execute (repeat for multiple prompts).
    #[arg(long = "prompt", required = true)]
    pub prompts: Vec<String>,
    /// AI models to run (comma-separated or repeated).
    #[arg(long = "model", value_delimiter = ',', required = true)]
    pub models: Vec<String>,
    /// Independent executions per prompt and model (1-10).
    #[arg(long)]
    pub runs: Option<u32>,
    /// 2-letter ISO country code (default US).
    #[arg(long)]
    pub country_code: Option<String>,
    /// ISO language code (default en).
    #[arg(long)]
    pub language_code: Option<String>,
    /// Saved tracking location ID belonging to project_id.
    #[arg(long)]
    pub location_id: Option<u64>,
    /// Stateless brand name for mention detection.
    #[arg(long)]
    pub brand: Option<String>,
    /// Stateless competitor names (comma-separated or repeated).
    #[arg(long = "competitor", value_delimiter = ',')]
    pub competitors: Vec<String>,
    /// Optional public HTTPS webhook URL notified when the batch finishes.
    #[arg(long)]
    pub webhook_url: Option<String>,
    /// Optional idempotency key to deduplicate retries.
    #[arg(long)]
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Args)]
pub struct StatusArgs {
    #[arg(long, default_value_t = 7)]
    pub range: u32,
}

#[derive(Debug, Args)]
pub struct DiffArgs {
    #[arg(long, default_value_t = 7)]
    pub range: u32,
    #[arg(long, default_value_t = 7)]
    pub compare: u32,
}

#[derive(Debug, Args)]
pub struct ReportArgs {
    #[arg(long, default_value_t = 7)]
    pub range: u32,
    #[arg(long)]
    pub markdown: bool,
}

#[derive(Debug, Args)]
pub struct WatchArgs {
    #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u64).range(5..))]
    pub interval: u64,
    #[arg(long, default_value_t = 7)]
    pub range: u32,
}

#[derive(Debug, Args)]
pub struct ExportArgs {
    #[arg(long, default_value = "llmpulse-export")]
    pub directory: String,
    #[arg(long)]
    pub from: Option<String>,
    #[arg(long)]
    pub to: Option<String>,
}

#[derive(Debug, Args)]
pub struct CompletionsArgs {
    #[arg(value_enum)]
    pub shell: Shell,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum HttpMethod {
    Get,
    Post,
    Patch,
    Delete,
}

#[derive(Debug, Args)]
pub struct ApiArgs {
    #[arg(value_enum)]
    pub method: HttpMethod,
    pub path: String,
    #[arg(short = 'q', long = "query", value_name = "KEY=VALUE")]
    pub query: Vec<String>,
    #[arg(long, help = "JSON request body")]
    pub body: Option<String>,
}

#[derive(Clone, Debug, Subcommand)]
pub enum AgentTrafficCommand {
    /// List per-URL AI bot and search crawler traffic (aggregated or by_day).
    Urls(AgentTrafficUrlsArgs),
    /// Summarize AI bot and search crawler traffic by Shared URL Segmentation.
    Segments(AgentTrafficSegmentsArgs),
    /// Compare AI bot crawls against human AI referral visits by operator.
    Referrals(AgentTrafficReferralsArgs),
    /// Inspect AI bot crawl health, exact HTTP codes, verification methods, and TTFB.
    Diagnostics(AgentTrafficDiagnosticsArgs),
    /// Create a bulk CSV or Parquet Agent Analytics export in EU R2.
    Export(AgentTrafficExportArgs),
    /// Retrieve status and signed download URL for an Agent Analytics export.
    ExportStatus {
        /// Public export identifier (e.g. aae_...).
        export_id: String,
    },
}

#[derive(Clone, Debug, Args)]
pub struct AgentTrafficFilterArgs {
    #[command(flatten)]
    pub dates: DateArgs,
    #[arg(long)]
    pub bot: Option<String>,
    #[arg(long)]
    pub company: Option<String>,
    #[arg(long)]
    pub host: Option<String>,
    #[arg(long)]
    pub path: Option<String>,
    #[arg(long, value_parser = ["contains", "exact"])]
    pub path_match: Option<String>,
    #[arg(long, value_parser = ["2xx", "3xx", "4xx", "5xx"])]
    pub status: Option<String>,
    #[arg(long)]
    pub dimension: Option<String>,
    #[arg(long)]
    pub verified_only: bool,
    #[arg(long)]
    pub active_pages_only: bool,
}

#[derive(Clone, Debug, Args)]
pub struct AgentTrafficUrlsArgs {
    #[command(flatten)]
    pub filters: AgentTrafficFilterArgs,
    #[arg(long, value_parser = ["aggregated", "by_day"])]
    pub view: Option<String>,
    #[arg(long)]
    pub segment: Option<String>,
    #[arg(long, value_parser = ["requests", "errors", "bytes", "avg_ttfb_ms", "last_seen", "first_seen", "day"])]
    pub sort: Option<String>,
    #[arg(long, value_parser = ["asc", "desc"])]
    pub sort_dir: Option<String>,
}

#[derive(Clone, Debug, Args)]
pub struct AgentTrafficSegmentsArgs {
    #[command(flatten)]
    pub filters: AgentTrafficFilterArgs,
}

#[derive(Clone, Debug, Args)]
pub struct AgentTrafficReferralsArgs {
    #[command(flatten)]
    pub dates: DateArgs,
    #[arg(long)]
    pub dimension: Option<String>,
    #[arg(long)]
    pub segment: Option<String>,
}

#[derive(Clone, Debug, Args)]
pub struct AgentTrafficDiagnosticsArgs {
    #[command(flatten)]
    pub dates: DateArgs,
    #[arg(long)]
    pub bot: Option<String>,
    #[arg(long, value_parser = ["ai_crawler", "ai_assistant", "ai_search", "reference"])]
    pub bot_category: Option<String>,
    #[arg(long)]
    pub host: Option<String>,
    #[arg(long)]
    pub dimension: Option<String>,
    #[arg(long)]
    pub segment: Option<String>,
    #[arg(long)]
    pub verified_only: bool,
    #[arg(long, value_parser = ["day", "week", "month"])]
    pub granularity: Option<String>,
}

#[derive(Clone, Debug, Args)]
pub struct AgentTrafficExportArgs {
    #[command(flatten)]
    pub filters: AgentTrafficFilterArgs,
    #[arg(long, default_value = "per_url", value_parser = ["per_url", "bots_summary", "segments_breakdown", "crawl_x_logs", "diagnostics_waste", "referrals_ratio"])]
    pub dataset: String,
    #[arg(long, default_value = "csv.gz", value_parser = ["csv.gz", "csv", "parquet"])]
    pub file_format: String,
    #[arg(long, value_parser = ["ai_crawler", "ai_assistant", "ai_search", "reference"])]
    pub bot_category: Option<String>,
    #[arg(long)]
    pub segment: Option<String>,
    #[arg(long)]
    pub inline: bool,
}

#[derive(Clone, Debug, Subcommand)]
pub enum UrlSegmentationsCommand {
    /// List Shared URL Segmentation dimensions for a project.
    List,
    /// Preview candidate URL segmentation rules or Segment Language DSL without saving.
    Preview(UrlSegmentationPreviewArgs),
    /// Create a Shared URL Segmentation dimension.
    Create(UrlSegmentationCreateArgs),
    /// Update a Shared URL Segmentation dimension.
    Update(UrlSegmentationUpdateArgs),
    /// Delete a Shared URL Segmentation dimension.
    Delete {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Clone, Debug, Args)]
pub struct UrlSegmentationPreviewArgs {
    /// Segment Language DSL source text.
    #[arg(long)]
    pub dsl_source: Option<String>,
    /// Path to a JSON file containing an array of rule objects.
    #[arg(long)]
    pub rules_file: Option<String>,
    #[arg(long)]
    pub strip_www: Option<bool>,
    #[arg(long)]
    pub other_label: Option<String>,
    /// Ask AI for additive rule suggestions covering unmatched URLs.
    #[arg(long)]
    pub suggest_unmatched: Option<bool>,
}

#[derive(Clone, Debug, Args)]
pub struct UrlSegmentationCreateArgs {
    #[arg(long)]
    pub name: String,
    #[arg(long)]
    pub slug: Option<String>,
    /// Segment Language DSL source text.
    #[arg(long)]
    pub dsl_source: Option<String>,
    /// Path to a JSON file containing an array of rule objects.
    #[arg(long)]
    pub rules_file: Option<String>,
    #[arg(long)]
    pub strip_www: Option<bool>,
    #[arg(long)]
    pub other_label: Option<String>,
}

#[derive(Clone, Debug, Args)]
pub struct UrlSegmentationUpdateArgs {
    pub id: u64,
    #[arg(long)]
    pub name: Option<String>,
    /// Segment Language DSL source text.
    #[arg(long)]
    pub dsl_source: Option<String>,
    /// Path to a JSON file containing an array of rule objects.
    #[arg(long)]
    pub rules_file: Option<String>,
    #[arg(long)]
    pub strip_www: Option<bool>,
    #[arg(long)]
    pub other_label: Option<String>,
}

#[derive(Clone, Debug, Subcommand)]
pub enum CrawlCommand {
    /// List historical and active Site Crawler runs.
    List {
        #[arg(long)]
        limit: Option<u32>,
    },
    /// Start a new Site Crawler run (optionally waiting and failing CI on regressions).
    Run(CrawlStartArgs),
    /// Get full summary and overview for one Site Crawler run (ID or "latest").
    Get {
        id: String,
        #[arg(long)]
        include_overview: Option<bool>,
        #[arg(long)]
        logs_days: Option<u32>,
    },
    /// Control an active Site Crawler run (pause, resume, cancel, speed).
    Control {
        id: String,
        #[arg(long, value_parser = ["pause", "resume", "cancel", "speed"])]
        action: String,
        #[arg(long)]
        max_rps: Option<f64>,
        #[arg(long)]
        finalize_partial: Option<bool>,
    },
    /// Fetch a live telemetry snapshot for an active crawl run.
    Live { id: String },
    /// Watch live crawl telemetry continuously in the terminal.
    Watch {
        id: String,
        #[arg(long, default_value_t = 2)]
        interval: u64,
    },
    /// Compare two completed Site Crawler runs for executive KPI deltas and robots.txt diff.
    Compare {
        id: String,
        #[arg(long)]
        base_run_id: Option<String>,
        #[arg(long)]
        sample_limit: Option<u32>,
    },
    /// List 5-state technical SEO and GEO crawl issues ranked by bot and AI impact.
    Issues {
        id: String,
        #[arg(long)]
        compare_run_id: Option<String>,
        #[arg(long)]
        issue_code: Option<String>,
        #[arg(long, value_parser = ["current", "new", "added", "removed", "missing"])]
        state: Option<String>,
        #[arg(long)]
        logs_days: Option<u32>,
        #[arg(long)]
        limit: Option<u32>,
        #[arg(long)]
        offset: Option<u32>,
    },
    /// Inspect site technical structure reports (robots, query_params, sitemaps, canonicals, redirects, hreflang, duplicates, js_parity).
    Structure {
        id: String,
        #[arg(long, value_parser = ["robots", "query_params", "sitemaps", "canonicals", "redirects", "hreflang", "duplicates", "js_parity"])]
        section: Option<String>,
        #[arg(long)]
        compare_run_id: Option<String>,
        #[arg(long)]
        logs_days: Option<u32>,
        #[arg(long)]
        limit: Option<u32>,
        #[arg(long)]
        offset: Option<u32>,
    },
    /// Query crawled URLs directly in DuckDB using presets, natural language, or structured filters.
    Query(CrawlQueryArgs),
    /// Inspect a single crawled URL (360-degree dossier).
    Inspect {
        id: String,
        #[arg(long)]
        url_id: Option<String>,
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        path: Option<String>,
        #[arg(long)]
        logs_days: Option<u32>,
    },
    /// Aggregate crawl metrics by Shared URL Segmentation dimension.
    Segments {
        id: String,
        #[arg(long)]
        dimension_id: Option<u64>,
        #[arg(long)]
        logs_days: Option<u32>,
    },
    /// Cross-join crawled pages with 30-day Agent Analytics server logs.
    LogsJoin {
        id: String,
        #[arg(long)]
        logs_days: Option<u32>,
        #[arg(long)]
        sample_limit: Option<u32>,
    },
    /// List boilerplate-stripped internal body inlinks for a URL.
    Inlinks {
        id: String,
        #[arg(long)]
        url_id: Option<String>,
        #[arg(long)]
        path: Option<String>,
        #[arg(long)]
        limit: Option<u32>,
        #[arg(long)]
        offset: Option<u32>,
    },
    /// Fetch archived raw or rendered Markdown/HTML (30-day archive) with optional diff.
    PageContent {
        id: String,
        #[arg(long)]
        url_id: Option<String>,
        #[arg(long)]
        path: Option<String>,
        #[arg(long, value_parser = ["markdown", "html"])]
        content_format: Option<String>,
        #[arg(long, value_parser = ["raw", "rendered"])]
        source: Option<String>,
        #[arg(long, value_parser = ["previous_run", "raw_vs_rendered"])]
        diff_mode: Option<String>,
        #[arg(long)]
        max_chars: Option<u32>,
        #[arg(long)]
        compare_run_id: Option<String>,
    },
    /// Manage CSS, Regex, and JSON-LD custom extractions.
    Extractions {
        #[command(subcommand)]
        command: CrawlExtractionsCommand,
    },
    /// Create an async or inline DuckDB bulk export (Parquet or csv.gz) in EU R2.
    Export(CrawlExportArgs),
    /// Check status and obtain a presigned download URL for a crawl export.
    ExportStatus { id: String, export_id: String },
}

#[derive(Clone, Debug, Args)]
pub struct CrawlStartArgs {
    #[arg(long)]
    pub start_url: Option<String>,
    #[arg(long, value_parser = ["standard", "list", "sitemap_only"])]
    pub mode: Option<String>,
    #[arg(long, value_parser = ["off", "smart", "full"])]
    pub render_mode: Option<String>,
    #[arg(long)]
    pub max_rendered_urls: Option<u64>,
    #[arg(long)]
    pub max_urls: Option<u64>,
    #[arg(long)]
    pub max_depth: Option<u32>,
    #[arg(long)]
    pub max_rps: Option<f64>,
    #[arg(long)]
    pub adaptive_speed: Option<bool>,
    #[arg(long)]
    pub respect_robots_txt: Option<bool>,
    #[arg(long)]
    pub capture_html_archive: Option<bool>,
    #[arg(long)]
    pub user_agent: Option<String>,
    #[arg(long)]
    pub virtual_robots_txt: Option<String>,
    /// File containing one seed URL per line (for mode=list).
    #[arg(long)]
    pub urls: Option<String>,
    /// Wait for the crawl to finish before exiting.
    #[arg(long)]
    pub wait: bool,
    /// Fail with non-zero exit code on regression rules (e.g. "ai_search_blocked>0,health_drop>5").
    #[arg(long)]
    pub fail_on_regression: Option<String>,
}

#[derive(Clone, Debug, Args)]
pub struct CrawlQueryArgs {
    pub id: String,
    #[arg(long, value_parser = [
        "ai_blocked",
        "ai_training_blocked",
        "crawl_waste",
        "non_indexable",
        "indexable",
        "js_parity_gaps",
        "broken_4xx_5xx",
        "redirect_chains",
        "duplicate_titles",
        "duplicate_content",
        "thin_content",
        "robots_blocked",
        "slow_pages",
        "orphans",
        "orphans_in_logs",
        "ai_cited",
        "high_value_deep"
    ])]
    pub preset: Option<String>,
    #[arg(long)]
    pub issue_code: Option<String>,
    #[arg(long)]
    pub nl_query: Option<String>,
    #[arg(long)]
    pub search: Option<String>,
    #[arg(long)]
    pub dimension_id: Option<u64>,
    #[arg(long)]
    pub segment: Option<String>,
    #[arg(long)]
    pub sort: Option<String>,
    #[arg(long, value_parser = ["asc", "desc"])]
    pub direction: Option<String>,
    #[arg(long)]
    pub limit: Option<u32>,
    #[arg(long)]
    pub offset: Option<u32>,
    #[arg(long)]
    pub logs_days: Option<u32>,
}

#[derive(Clone, Debug, Subcommand)]
pub enum CrawlExtractionsCommand {
    /// List custom extraction rules configured on the project.
    List,
    /// Create a CSS, Regex, or JSON-LD custom extraction rule.
    Create {
        #[arg(long)]
        name: String,
        #[arg(long)]
        slug: Option<String>,
        #[arg(long, value_parser = ["css", "regex", "jsonld"])]
        extractor_type: String,
        #[arg(long)]
        expression: String,
        #[arg(long)]
        attribute_name: Option<String>,
        #[arg(long)]
        group_index: Option<u32>,
    },
    /// Delete a custom extraction rule by ID.
    Delete {
        id: u64,
        #[arg(long)]
        yes: bool,
    },
    /// Re-run all project custom extractions retroactively over the 30-day HTML archive.
    Run {
        id: String,
        #[arg(long, value_parser = ["raw", "rendered"])]
        source: Option<String>,
    },
}

#[derive(Clone, Debug, Args)]
pub struct CrawlExportArgs {
    pub id: String,
    #[arg(long, value_parser = ["urls", "logs_join", "inlinks", "issues", "hreflang"])]
    pub dataset: Option<String>,
    #[arg(long, value_parser = ["parquet", "csv.gz"])]
    pub file_format: Option<String>,
    #[arg(long)]
    pub preset: Option<String>,
    #[arg(long)]
    pub issue_code: Option<String>,
    #[arg(long)]
    pub search: Option<String>,
    #[arg(long)]
    pub dimension_id: Option<u64>,
    #[arg(long)]
    pub segment: Option<String>,
    #[arg(long)]
    pub include_extractions: Option<bool>,
    #[arg(long)]
    pub inline: Option<bool>,
}
