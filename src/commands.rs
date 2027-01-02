use std::{
    fs,
    io::{self, IsTerminal},
    path::PathBuf,
    time::Duration,
};

use chrono::{Duration as ChronoDuration, Utc};
use clap::CommandFactory;
use dialoguer::{Confirm, Password, Select};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    cli::*,
    client::{ApiClient, ApiResponse},
    config::{self, Overrides},
    error::{CliError, Result},
    output::{self, OutputFormat},
    query::{Query, QueryExt, compact_object},
};

pub async fn run(cli: Cli) -> Result<()> {
    let Cli { global, command } = cli;
    match command {
        Command::Config { command } => run_config(command),
        Command::Completions(args) => {
            let mut command = Cli::command();
            clap_complete::generate(args.shell, &mut command, "llmpulse", &mut io::stdout());
            Ok(())
        }
        Command::Login => run_login(&global).await,
        command => {
            let client = client_from_global(&global)?;
            run_api_command(&client, &global, command).await
        }
    }
}

fn client_from_global(global: &GlobalArgs) -> Result<ApiClient> {
    ApiClient::new(config::resolve(Overrides {
        api_key: global.api_key.clone(),
        base_url: global.base_url.clone(),
        project_id: global.project_id,
        verbose: global.verbose,
    })?)
}

fn run_config(command: ConfigCommand) -> Result<()> {
    match command {
        ConfigCommand::Set { key, value } => {
            config::set_value(&key, &value)?;
            println!("Set {key}");
        }
        ConfigCommand::Get { key } => {
            if let Some(mut value) = config::get_value(&key)? {
                if key == "api_key" {
                    value = config::mask_api_key(&value);
                }
                println!("{value}");
            }
        }
        ConfigCommand::Show => {
            let mut value = serde_json::to_value(config::read_config()?)?;
            if let Some(api_key) = value.get_mut("api_key")
                && let Some(raw) = api_key.as_str()
            {
                *api_key = Value::String(config::mask_api_key(raw));
            }
            output::print(&value, OutputFormat::Json)?;
        }
        ConfigCommand::Use { profile } => {
            config::set_active_profile(&profile)?;
            println!("Active profile: {profile}");
        }
        ConfigCommand::Profiles => {
            let active = config::active_profile()?;
            for profile in config::list_profiles()? {
                let marker = if active.as_deref() == Some(profile.as_str()) {
                    "*"
                } else {
                    " "
                };
                println!("{marker} {profile}");
            }
        }
    }
    Ok(())
}

async fn run_login(global: &GlobalArgs) -> Result<()> {
    let interactive = io::stdin().is_terminal();
    let api_key = if let Some(api_key) = &global.api_key {
        api_key.clone()
    } else if let Ok(api_key) = std::env::var("LLMPULSE_API_KEY") {
        api_key
    } else if interactive {
        Password::new()
            .with_prompt("LLM Pulse API key")
            .interact()?
    } else {
        return Err(CliError::Usage(
            "Pass --api-key or set LLMPULSE_API_KEY when login is not interactive".into(),
        ));
    };

    let resolved = config::resolve(Overrides {
        api_key: Some(api_key.clone()),
        base_url: global.base_url.clone(),
        project_id: global.project_id,
        verbose: global.verbose,
    })?;
    let client = ApiClient::new(resolved)?;
    let mut ping_query = Query::new();
    ping_query.push_opt("project_id", global.project_id);
    client.get("/ping", &ping_query).await?;
    config::set_value("api_key", &api_key)?;
    if let Some(base_url) = &global.base_url {
        config::set_value("base_url", base_url)?;
    }

    let project_id = if let Some(project_id) = global.project_id {
        Some(project_id)
    } else if interactive {
        choose_project(&client).await?
    } else {
        None
    };
    if let Some(project_id) = project_id {
        config::set_value("default_project_id", &project_id.to_string())?;
    }
    println!("API key verified and configuration saved");
    Ok(())
}

async fn choose_project(client: &ApiClient) -> Result<Option<u64>> {
    let response = client.get("/dimensions/projects", &Vec::new()).await?;
    let Some(projects) = output::extract_array(&response.data) else {
        return Ok(None);
    };
    let choices = projects
        .iter()
        .filter_map(|project| {
            let id = project.get("id")?.as_u64()?;
            let name = project
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Unnamed project");
            Some((id, format!("{name} ({id})")))
        })
        .collect::<Vec<_>>();
    match choices.len() {
        0 => Ok(None),
        1 => Ok(Some(choices[0].0)),
        _ => {
            let labels = choices.iter().map(|(_, label)| label).collect::<Vec<_>>();
            let selected = Select::new()
                .with_prompt("Default project")
                .items(&labels)
                .interact()?;
            Ok(Some(choices[selected].0))
        }
    }
}

async fn run_api_command(client: &ApiClient, global: &GlobalArgs, command: Command) -> Result<()> {
    match command {
        Command::Ping => {
            let mut query = Query::new();
            query.push_opt("project_id", global.project_id);
            print_response(client.get("/ping", &query).await?, global.output, false)
        }
        Command::Status(args) => run_status(client, global, args.range).await,
        Command::Dimensions { command } => run_dimensions(client, global, command).await,
        Command::Metrics { command } => run_metrics(client, global, command).await,
        Command::SearchConsole { command } => run_search_console(client, global, command).await,
        Command::BingWebmaster { command } => run_bing_webmaster(client, global, command).await,
        Command::FactCheck { command } => run_fact_check(client, global, command).await,
        Command::WebAnalytics { command } => run_web_analytics(client, global, command).await,
        Command::Citations { command } => run_citations(client, global, command).await,
        Command::Answers { command } => run_answers(client, global, command).await,
        Command::Sentiments { command } => run_sentiments(client, global, command).await,
        Command::CustomReports { command } => run_custom_reports(client, global, command).await,
        Command::Recommendations { command } => run_recommendations(client, global, command).await,
        Command::IntelligenceTasks { command } => {
            run_intelligence_tasks(client, global, command).await
        }
        Command::Prompts { command } => run_prompts(client, global, command).await,
        Command::Locations { command } => run_locations(client, global, command).await,
        Command::Competitors { command } => run_competitors(client, global, command).await,
        Command::Projects { command } => run_projects(client, global, command).await,
        Command::Collections { command } => run_collections(client, global, command).await,
        Command::Annotations { command } => run_annotations(client, global, command).await,
        Command::UrlLists { command } => run_url_lists(client, global, command).await,
        Command::AgentTraffic { command } => run_agent_traffic(client, global, command).await,
        Command::UrlSegmentations { command } => {
            run_url_segmentations(client, global, command).await
        }
        Command::Team { command } => run_team(client, global, command).await,
        Command::ApiKeys { command } => run_api_keys(client, global, command).await,
        Command::Cms { command } => run_cms(client, global, command).await,
        Command::Store { command } => run_store(client, global, command).await,
        Command::Reports { command } => run_reports(client, global, command).await,
        Command::GeoAudits { command } => run_geo_audits(client, global, command).await,
        Command::AgentReadiness { command } => run_agent_readiness(client, global, command).await,
        Command::AgentSimulations { command } => {
            run_agent_simulations(client, global, command).await
        }
        Command::Webhooks { command } => run_webhooks(client, global, command).await,
        Command::OnDemand { command } => run_on_demand(client, global, command).await,
        Command::Crawl { command } => run_crawl(client, global, command).await,
        Command::Account => print_response(
            client.get("/account", &Vec::new()).await?,
            global.output,
            false,
        ),
        Command::Reputation { command } => run_reputation(client, global, command).await,
        Command::Studies { command } => run_studies(client, global, command).await,
        Command::Diff(args) => run_diff(client, global, args).await,
        Command::Report(args) => run_report(client, global, args).await,
        Command::Watch(args) => run_watch(client, global, args).await,
        Command::Export(args) => run_export(client, global, args).await,
        Command::Api(args) => run_raw_api(client, global, args).await,
        Command::Login | Command::Config { .. } | Command::Completions(_) => unreachable!(),
    }
}

fn project_query(client: &ApiClient) -> Result<Query> {
    Ok(vec![(
        "project_id".into(),
        client.project_id()?.to_string(),
    )])
}

fn add_dates(query: &mut Query, dates: &DateArgs, include_range: bool) {
    if include_range {
        query.push_opt("range", dates.range);
    }
    query.push_opt("from", dates.from.as_deref());
    query.push_opt("to", dates.to.as_deref());
}

fn add_filters(query: &mut Query, filters: &FilterArgs, include_range: bool) {
    query.push_opt("model", filters.model.as_deref());
    query.push_opt("collection_id", filters.collection_id.as_deref());
    query.push_opt("country_code", filters.country_code.as_deref());
    query.push_opt("location_id", filters.location_id.as_deref());
    query.push_opt("language_code", filters.language_code.as_deref());
    query.push_opt("prompt", filters.prompt);
    query.push_opt("prompt_type", filters.prompt_type.as_deref());
    query.push_opt("brand_kind", filters.brand_kind.as_deref());
    add_dates(query, &filters.dates, include_range);
}

fn add_url_list_filters(query: &mut Query, filters: &UrlListFilterArgs) {
    query.push_opt("model", filters.model.as_deref());
    query.push_opt("collection_id", filters.collection_id.as_deref());
    query.push_opt("country_code", filters.country_code.as_deref());
    query.push_opt("location_id", filters.location_id.as_deref());
    query.push_opt("language_code", filters.language_code.as_deref());
    query.push_opt("prompt", filters.prompt);
    query.push_opt("brand_kind", filters.brand_kind.as_deref());
    add_dates(query, &filters.dates, true);
}

fn add_owned_media_filters(query: &mut Query, filters: &OwnedMediaFilterArgs) {
    query.push_opt("model", filters.model.as_deref());
    query.push_opt("collection_id", filters.collection_id.as_deref());
    query.push_opt("country_code", filters.country_code.as_deref());
    query.push_opt("location_id", filters.location_id.as_deref());
    query.push_opt("language_code", filters.language_code.as_deref());
    query.push_opt("brand_kind", filters.brand_kind.as_deref());
    add_dates(query, &filters.dates, true);
}

fn add_pagination(query: &mut Query, global: &GlobalArgs) {
    query.push_opt("page", global.page);
    query.push_opt("per_page", global.per_page);
}

fn add_csv_values<T: ToString>(query: &mut Query, key: &str, values: &[T]) {
    if !values.is_empty() {
        query.push((
            key.to_owned(),
            values
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(","),
        ));
    }
}

async fn list_get(
    client: &ApiClient,
    global: &GlobalArgs,
    path: &str,
    mut query: Query,
) -> Result<()> {
    if global.all {
        let value = fetch_all(client, path, query).await?;
        output::print(&value, global.output)?;
        if let Some(rows) = value.as_array() {
            eprintln!("Fetched {} records", rows.len());
        }
        return Ok(());
    }
    add_pagination(&mut query, global);
    print_response(client.get(path, &query).await?, global.output, true)
}

async fn fetch_all(client: &ApiClient, path: &str, base_query: Query) -> Result<Value> {
    let mut all = Vec::new();
    let mut page = 1;
    loop {
        let mut query = base_query.clone();
        query.push(("page".into(), page.to_string()));
        query.push(("per_page".into(), "100".into()));
        let response = client.get(path, &query).await?;
        let Some(rows) = output::extract_array(&response.data) else {
            return Ok(response.data);
        };
        let count = rows.len();
        all.extend(rows.iter().cloned());
        if count < 100 {
            break;
        }
        page += 1;
    }
    Ok(Value::Array(all))
}

fn print_response(response: ApiResponse, format: OutputFormat, list: bool) -> Result<()> {
    let value = if list {
        output::extract_array(&response.data)
            .map(|rows| Value::Array(rows.clone()))
            .unwrap_or_else(|| response.data.clone())
    } else {
        response.data.clone()
    };
    output::print(&value, format)?;
    if list {
        output::print_pagination_meta(&response.data);
    }
    Ok(())
}

fn optional_vec<T: Serialize>(values: &[T]) -> Value {
    if values.is_empty() {
        Value::Null
    } else {
        json!(values)
    }
}

fn confirm_delete(resource: &str, yes: bool) -> Result<()> {
    confirm_write(
        &format!("Deleting {resource}"),
        &format!("Delete {resource}? This cannot be undone"),
        "Delete cancelled",
        yes,
    )
}

fn confirm_archive(resource: &str, yes: bool) -> Result<()> {
    confirm_write(
        &format!("Archiving {resource}"),
        &format!("Archive {resource}? It stops running until it is created again"),
        "Archive cancelled",
        yes,
    )
}

fn confirm_write(action: &str, prompt: &str, cancelled: &str, yes: bool) -> Result<()> {
    if yes {
        return Ok(());
    }
    if !io::stdin().is_terminal() {
        return Err(CliError::Usage(format!(
            "{action} requires --yes when input is not interactive"
        )));
    }
    let confirmed = Confirm::new()
        .with_prompt(prompt)
        .default(false)
        .interact()?;
    if confirmed {
        Ok(())
    } else {
        Err(CliError::Usage(cancelled.into()))
    }
}

async fn run_dimensions(
    client: &ApiClient,
    global: &GlobalArgs,
    command: DimensionsCommand,
) -> Result<()> {
    match command {
        DimensionsCommand::Projects { command } => match command {
            ProjectsDimensionCommand::List { pitch } => {
                let mut query = Query::new();
                query.push_opt("pitch", pitch.as_deref());
                list_get(client, global, "/dimensions/projects", query).await
            }
            ProjectsDimensionCommand::Get { id } => print_response(
                client
                    .get(&format!("/dimensions/projects/{id}"), &Vec::new())
                    .await?,
                global.output,
                false,
            ),
        },
        DimensionsCommand::Competitors { command } => match command {
            CompetitorsDimensionCommand::List(args) => {
                dimension_list(client, global, "/dimensions/competitors", *args).await
            }
            CompetitorsDimensionCommand::Get { id } => print_response(
                client
                    .get(&format!("/dimensions/competitors/{id}"), &Vec::new())
                    .await?,
                global.output,
                false,
            ),
        },
        DimensionsCommand::Collections(args) => {
            dimension_list(client, global, "/dimensions/collections", args).await
        }
        DimensionsCommand::Tags(args) => {
            dimension_list(client, global, "/dimensions/tags", args).await
        }
        DimensionsCommand::Models(args) => {
            dimension_list(client, global, "/dimensions/models", args).await
        }
        DimensionsCommand::Locales(args) => {
            dimension_list(client, global, "/dimensions/locales", args).await
        }
        DimensionsCommand::Sentiments(args) => {
            dimension_list(client, global, "/dimensions/sentiments", args).await
        }
        DimensionsCommand::Prompts(args) => {
            dimension_list(client, global, "/dimensions/prompts", args).await
        }
        DimensionsCommand::Executions(args) => {
            dimension_list(client, global, "/dimensions/prompt_executions", args).await
        }
        DimensionsCommand::Sources(args) => {
            dimension_list(client, global, "/dimensions/sources", args).await
        }
        DimensionsCommand::Mentions(args) => {
            dimension_list(client, global, "/dimensions/mentions", args).await
        }
        DimensionsCommand::Citations(args) => {
            dimension_list(client, global, "/dimensions/citations", args).await
        }
        DimensionsCommand::CompetitorMentions(args) => {
            dimension_list(client, global, "/dimensions/competitor_mentions", args).await
        }
        DimensionsCommand::CompetitorCitations(args) => {
            dimension_list(client, global, "/dimensions/competitor_citations", args).await
        }
        DimensionsCommand::AllMentions(args) => {
            dimension_list(client, global, "/dimensions/all_mentions", args).await
        }
        DimensionsCommand::AllCitations(args) => {
            dimension_list(client, global, "/dimensions/all_citations", args).await
        }
        DimensionsCommand::AgentBots => print_response(
            client.get("/dimensions/agent_bots", &Vec::new()).await?,
            global.output,
            false,
        ),
        DimensionsCommand::Shopping(args) => {
            dimension_list(client, global, "/dimensions/shopping", args).await
        }
        DimensionsCommand::Ads(args) => {
            dimension_list(client, global, "/dimensions/ads", args).await
        }
        DimensionsCommand::LocalBusinesses(args) => {
            dimension_list(client, global, "/dimensions/local_businesses", args).await
        }
        DimensionsCommand::OwnedMedia(args) => {
            dimension_list(client, global, "/dimensions/owned_media", args).await
        }
        DimensionsCommand::OwnedMediaSummary(args) => {
            let mut query = project_query(client)?;
            query.push(("provider".into(), args.provider));
            add_owned_media_filters(&mut query, &args.filters);
            print_response(
                client
                    .get("/dimensions/owned_media/summary", &query)
                    .await?,
                global.output,
                false,
            )
        }
        // The API itself refuses a request with neither --url nor --profile.
        DimensionsCommand::OwnedMediaCitingPrompts(args) => {
            let mut query = project_query(client)?;
            query.push(("provider".into(), args.provider));
            query.push_opt("url", args.url.as_deref());
            query.push_opt("profile", args.profile.as_deref());
            add_owned_media_filters(&mut query, &args.filters);
            list_get(
                client,
                global,
                "/dimensions/owned_media/citing_prompts",
                query,
            )
            .await
        }
        DimensionsCommand::Reddit(args) => {
            dimension_list(client, global, "/dimensions/reddit", args).await
        }
        DimensionsCommand::QueryFanOuts(args) => {
            dimension_list(client, global, "/dimensions/query_fan_outs", args).await
        }
    }
}

async fn dimension_list(
    client: &ApiClient,
    global: &GlobalArgs,
    path: &str,
    args: DimensionListArgs,
) -> Result<()> {
    let mut query = project_query(client)?;
    add_filters(&mut query, &args.filters, true);
    add_csv_values(&mut query, "competitors", &args.competitors);
    query.push_bool("include_project_brand", args.include_project_brand);
    // Only the shopping, ads, local business, owned-media and Reddit lists read these; the
    // others ignore what is absent, exactly as include_project_brand already
    // does, so one shared struct stays cheaper than five near-identical ones.
    query.push_opt("view", args.view.as_deref());
    query.push_opt("order", args.order.as_deref());
    query.push_opt("direction", args.direction.as_deref());
    query.push_opt("query", args.query.as_deref());
    query.push_bool("owned", args.owned);
    query.push_opt("provider", args.provider.as_deref());
    query.push_opt("store", args.store.as_deref());
    query.push_opt("subreddit", args.subreddit.as_deref());
    query.push_opt("author", args.author.as_deref());
    query.push_opt("status", args.status.as_deref());
    query.push_opt("brand", args.brand.as_deref());
    query.push_opt("mention_filter", args.mention_filter.as_deref());
    query.push_opt("citation_filter", args.citation_filter.as_deref());
    query.push_opt("source_type", args.source_type.as_deref());
    query.push_bool("inline_only", args.inline_only);
    query.push_opt("site_kind", args.site_kind.as_deref());
    query.push_opt("owner_type", args.owner_type.as_deref());
    query.push_opt("page_kind", args.page_kind.as_deref());
    query.push_opt("authorship", args.authorship.as_deref());
    list_get(client, global, path, query).await
}

async fn run_reputation(
    client: &ApiClient,
    global: &GlobalArgs,
    command: ReputationCommand,
) -> Result<()> {
    match command {
        ReputationCommand::List(args) => {
            dimension_list(client, global, "/reputation/reports", *args).await
        }
        ReputationCommand::Get {
            id,
            model,
            brand,
            dimension,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("model", model);
            query.push_opt("brand", brand);
            query.push_opt("dimension", dimension);
            add_pagination(&mut query, global);
            print_response(
                client
                    .get(&format!("/reputation/reports/{id}"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        ReputationCommand::Create { recalculate } => {
            let body = json!({
                "project_id": client.project_id()?,
                "recalculate": recalculate,
            });
            print_response(
                client.post("/reputation/reports", body).await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_studies(
    client: &ApiClient,
    global: &GlobalArgs,
    command: StudiesCommand,
) -> Result<()> {
    match command {
        StudiesCommand::List(args) => dimension_list(client, global, "/studies", *args).await,
        StudiesCommand::Get { id } => print_response(
            client
                .get(&format!("/studies/{id}"), &project_query(client)?)
                .await?,
            global.output,
            false,
        ),
        StudiesCommand::Report {
            id,
            report_id,
            model,
            subject,
            dimension,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("model", model);
            query.push_opt("subject", subject);
            query.push_opt("dimension", dimension);
            add_pagination(&mut query, global);
            print_response(
                client
                    .get(&format!("/studies/{id}/reports/{report_id}"), &query)
                    .await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_metrics(
    client: &ApiClient,
    global: &GlobalArgs,
    command: MetricsCommand,
) -> Result<()> {
    match command {
        MetricsCommand::Timeseries(args) => {
            metric_get(client, global, "/metrics/timeseries", args, false).await
        }
        MetricsCommand::Summary(args) => {
            metric_get(client, global, "/metrics/summary", args, false).await
        }
        MetricsCommand::PromptSummary(args) => {
            let mut query = metric_query(client, &args.metrics)?;
            query.push_opt("sort", args.sort);
            query.push_opt("sort_dir", Some(args.sort_dir));
            query.push_opt("breakdown", args.breakdown);
            list_get(client, global, "/metrics/prompt_summary", query).await
        }
        MetricsCommand::Sov(args) => metric_get(client, global, "/metrics/sov", args, false).await,
        MetricsCommand::TopSources(args) => {
            let mut query = metric_query(client, &args.metrics)?;
            query.push_opt("sort", args.sort);
            query.push_opt("query", args.query);
            query.push_opt("source_type", args.source_type);
            query.push_bool("inline_only", args.inline_only);
            query.push_opt("site_kind", args.site_kind);
            query.push_opt("owner_type", args.owner_type);
            add_csv_values(&mut query, "collection_ids", &args.collection_ids);
            add_csv_values(&mut query, "domains", &args.domains);
            list_get(client, global, "/metrics/top_sources", query).await
        }
        MetricsCommand::Locations(args) => {
            let mut query = project_query(client)?;
            add_owned_media_filters(&mut query, &args.filters);
            add_csv_values(&mut query, "collection_ids", &args.collection_ids);
            print_response(
                client.get("/metrics/locations", &query).await?,
                global.output,
                false,
            )
        }
        MetricsCommand::AgentTraffic(args) => {
            let mut query = project_query(client)?;
            add_dates(&mut query, &args.dates, true);
            query.push_opt("bot", args.bot);
            query.push_opt("company", args.company);
            query.push_opt("group_by", args.group_by);
            query.push_opt("granularity", args.granularity);
            print_response(
                client.get("/metrics/agent_traffic", &query).await?,
                global.output,
                false,
            )
        }
        MetricsCommand::AiTraffic(args) => {
            let mut query = project_query(client)?;
            add_dates(&mut query, &args.dates, true);
            query.push_opt("source", args.source);
            query.push_opt("granularity", args.granularity);
            print_response(
                client.get("/metrics/ai_traffic", &query).await?,
                global.output,
                false,
            )
        }
        MetricsCommand::AiModelSummary(args) => {
            ai_model_get(
                client,
                global,
                "/reports/ai_model_insights/summary",
                args,
                false,
            )
            .await
        }
        MetricsCommand::AiModelPositions(args) => {
            ai_model_get(
                client,
                global,
                "/reports/ai_model_insights/position_distribution",
                args,
                false,
            )
            .await
        }
        MetricsCommand::AiOverviewResults(args) => {
            ai_model_get(
                client,
                global,
                "/reports/ai_model_insights/ai_overview_results",
                args,
                true,
            )
            .await
        }
        MetricsCommand::DeclinedAnswers(args) => {
            ai_model_get(
                client,
                global,
                "/reports/ai_model_insights/declined_answers",
                args,
                true,
            )
            .await
        }
        MetricsCommand::CitationsPerAnswer(args) => {
            ai_model_get(
                client,
                global,
                "/reports/ai_model_insights/citations_per_answer",
                args,
                false,
            )
            .await
        }
    }
}

fn metric_query(client: &ApiClient, args: &MetricArgs) -> Result<Query> {
    let mut query = project_query(client)?;
    add_filters(&mut query, &args.filters, true);
    add_csv_values(&mut query, "metrics", &args.metrics);
    query.push_opt("granularity", args.granularity.as_deref());
    add_csv_values(&mut query, "competitors", &args.competitors);
    query.push_opt("include_project", args.include_project);
    query.push_opt("group_by", args.group_by.as_deref());
    query.push_opt("view", args.view.as_deref());
    Ok(query)
}

async fn metric_get(
    client: &ApiClient,
    global: &GlobalArgs,
    path: &str,
    args: MetricArgs,
    list: bool,
) -> Result<()> {
    let query = metric_query(client, &args)?;
    if list {
        list_get(client, global, path, query).await
    } else {
        print_response(client.get(path, &query).await?, global.output, false)
    }
}

async fn ai_model_get(
    client: &ApiClient,
    global: &GlobalArgs,
    path: &str,
    args: AiModelArgs,
    list: bool,
) -> Result<()> {
    let mut query = project_query(client)?;
    add_filters(&mut query, &args.filters, true);
    query.push_opt("granularity", args.granularity);
    add_csv_values(&mut query, "competitors", &args.competitors);
    query.push_opt("brand1", args.brand1);
    query.push_opt("brand2", args.brand2);
    if list {
        list_get(client, global, path, query).await
    } else {
        print_response(client.get(path, &query).await?, global.output, false)
    }
}

async fn run_search_console(
    client: &ApiClient,
    global: &GlobalArgs,
    command: SearchConsoleCommand,
) -> Result<()> {
    let (path, args, list) = match command {
        SearchConsoleCommand::Properties => {
            return print_response(
                client
                    .get("/search_console/properties", &project_query(client)?)
                    .await?,
                global.output,
                false,
            );
        }
        SearchConsoleCommand::Schema => {
            return print_response(
                client
                    .get("/search_console/schema", &project_query(client)?)
                    .await?,
                global.output,
                false,
            );
        }
        SearchConsoleCommand::Query(args) => {
            let text = match (args.source.query, args.source.file) {
                (Some(query), _) => query,
                (None, Some(file)) => fs::read_to_string(&file).map_err(|error| {
                    CliError::Usage(format!("--file: cannot read {file}: {error}"))
                })?,
                (None, None) => unreachable!("clap requires --query or --file"),
            };
            let query_value: Value = serde_json::from_str(&text).map_err(|error| {
                CliError::Usage(format!("--query must be a valid JSON object: {error}"))
            })?;
            let mut body = json!({
                "project_id": client.project_id()?,
                "query": query_value,
            });
            if let Some(property) = args.property {
                body["property"] = Value::String(property);
            }
            return print_response(
                client.post("/search_console/query", body).await?,
                global.output,
                false,
            );
        }
        SearchConsoleCommand::AiComparison(args) => {
            let mut query = project_query(client)?;
            add_dates(&mut query, &args.dates, true);
            query.push_opt("property", args.property);
            query.push_opt("search_type", args.search_type);
            query.push_opt("country", args.country);
            query.push_opt("device", args.device);
            query.push_opt("filters", args.filters);
            query.push_opt("data_state", args.data_state);
            query.push_opt("compare", args.compare);
            query.push_opt("view", args.view);
            query.push_opt("section", args.section);
            query.push_opt("search", args.search);
            query.push_opt("sort", args.sort);
            query.push_opt("direction", args.direction);
            query.push_opt("min_impressions", args.min_impressions);
            return list_get(client, global, "/search_console/ai_comparison", query).await;
        }
        SearchConsoleCommand::BingComparison(args) => {
            let mut query = project_query(client)?;
            add_dates(&mut query, &args.dates, true);
            query.push_opt("property", args.property);
            query.push_opt("site", args.site);
            query.push_opt("dimension", args.dimension);
            query.push_opt("presence", args.presence);
            query.push_opt("search", args.search);
            query.push_opt("sort", args.sort);
            query.push_opt("direction", args.direction);
            return list_get(client, global, "/search_console/bing_comparison", query).await;
        }
        SearchConsoleCommand::Summary(args) => ("/search_console/summary", args, false),
        SearchConsoleCommand::Timeseries(args) => ("/search_console/timeseries", args, false),
        SearchConsoleCommand::Queries(args) => ("/search_console/queries", args, true),
        SearchConsoleCommand::Pages(args) => ("/search_console/pages", args, true),
        SearchConsoleCommand::Rows(args) => ("/search_console/rows", args, true),
        SearchConsoleCommand::Opportunities(args) => ("/search_console/opportunities", args, true),
        SearchConsoleCommand::Cannibalization(args) => {
            ("/search_console/cannibalization", args, true)
        }
        SearchConsoleCommand::Decay(args) => ("/search_console/decay", args, true),
        SearchConsoleCommand::BrandSplit(args) => ("/search_console/brand_split", args, false),
        SearchConsoleCommand::AiVisibilityGaps(args) => {
            ("/search_console/ai_visibility_gaps", args, true)
        }
    };
    let mut query = project_query(client)?;
    add_dates(&mut query, &args.dates, true);
    query.push_opt("property", args.property);
    query.push_opt("dimension", args.dimension);
    query.push_opt("granularity", args.granularity);
    query.push_opt("sort", args.sort);
    query.push_opt("search_type", args.search_type);
    query.push_opt("scope", args.scope);
    query.push_opt("data_state", args.data_state);
    // One JSON value, which is how the API takes an array of objects.
    query.push_opt("filters", args.filters);
    query.push_opt("limit", args.limit);
    query.push_opt("aggregation_type", args.aggregation_type);
    query.push_opt("start_row", args.start_row);
    query.push_opt("dimensions", args.dimensions);
    query.push_opt("min_impressions", args.min_impressions);
    query.push_opt("min_position", args.min_position);
    query.push_opt("max_position", args.max_position);
    query.push_opt("min_share", args.min_share);
    query.push_opt("min_clicks", args.min_clicks);
    query.push_bool("unmatched_only", args.unmatched_only);
    if list {
        list_get(client, global, path, query).await
    } else {
        print_response(client.get(path, &query).await?, global.output, false)
    }
}

async fn run_bing_webmaster(
    client: &ApiClient,
    global: &GlobalArgs,
    command: BingWebmasterCommand,
) -> Result<()> {
    let (path, args, list) = match command {
        BingWebmasterCommand::Summary(args) => ("/bing_webmaster/summary", args, false),
        BingWebmasterCommand::Timeseries(args) => ("/bing_webmaster/timeseries", args, false),
        BingWebmasterCommand::Queries(args) => ("/bing_webmaster/queries", args, true),
        BingWebmasterCommand::Pages(args) => ("/bing_webmaster/pages", args, true),
    };
    let mut query = project_query(client)?;
    add_dates(&mut query, &args.dates, true);
    query.push_opt("site", args.site);
    query.push_opt("granularity", args.granularity);
    query.push_opt("sort", args.sort);
    if list {
        list_get(client, global, path, query).await
    } else {
        print_response(client.get(path, &query).await?, global.output, false)
    }
}

async fn run_fact_check(
    client: &ApiClient,
    global: &GlobalArgs,
    command: FactCheckCommand,
) -> Result<()> {
    let mut query = project_query(client)?;
    match command {
        FactCheckCommand::Runs {
            mode,
            status,
            fact_sheet_id,
        } => {
            query.push_opt("mode", mode);
            query.push_opt("status", status);
            query.push_opt("fact_sheet_id", fact_sheet_id);
            list_get(client, global, "/fact_check/runs", query).await
        }
        FactCheckCommand::Launch {
            mode,
            fact_sheet_id,
            refresh_facts,
        } => {
            let mut body = serde_json::Map::new();
            body.insert("project_id".to_string(), json!(client.project_id()?));
            if let Some(m) = mode {
                body.insert("mode".to_string(), json!(m));
            }
            if let Some(id) = fact_sheet_id {
                body.insert("fact_sheet_id".to_string(), json!(id));
            }
            if refresh_facts {
                body.insert("refresh_facts".to_string(), json!(true));
            }
            print_response(
                client.post("/fact_check/runs", Value::Object(body)).await?,
                global.output,
                false,
            )
        }
        FactCheckCommand::Summary {
            run_id,
            model,
            fact_sheet_id,
        } => {
            query.push_opt("run_id", run_id);
            query.push_opt("model", model);
            query.push_opt("fact_sheet_id", fact_sheet_id);
            print_response(
                client.get("/fact_check/summary", &query).await?,
                global.output,
                false,
            )
        }
        FactCheckCommand::Findings(args) => {
            query.push_opt("run_id", args.run_id);
            query.push_opt("status", args.status);
            query.push_opt("model", args.model);
            query.push_opt("fact_sheet_id", args.fact_sheet_id);
            list_get(client, global, "/fact_check/findings", query).await
        }
        FactCheckCommand::Finding { id } => print_response(
            client
                .get(&format!("/fact_check/findings/{id}"), &query)
                .await?,
            global.output,
            false,
        ),
        FactCheckCommand::Facts {
            status,
            fact_sheet_id,
        } => {
            query.push_opt("status", status);
            query.push_opt("fact_sheet_id", fact_sheet_id);
            print_response(
                client.get("/fact_check/facts", &query).await?,
                global.output,
                true,
            )
        }
        FactCheckCommand::Sheets { status } => {
            query.push_opt("status", status);
            list_get(client, global, "/fact_check/sheets", query).await
        }
    }
}

async fn run_web_analytics(
    client: &ApiClient,
    global: &GlobalArgs,
    command: WebAnalyticsCommand,
) -> Result<()> {
    match command {
        WebAnalyticsCommand::Schema => print_response(
            client
                .get("/web_analytics/schema", &project_query(client)?)
                .await?,
            global.output,
            false,
        ),
        WebAnalyticsCommand::Query(args) => {
            let text = match (args.query, args.file) {
                (Some(query), _) => query,
                (None, Some(file)) => fs::read_to_string(&file).map_err(|error| {
                    CliError::Usage(format!("--file: cannot read {file}: {error}"))
                })?,
                (None, None) => unreachable!("clap requires --query or --file"),
            };
            let body = json!({
                "project_id": client.project_id()?,
                "query": web_analytics_query_value(&text),
            });
            print_response(
                client.post("/web_analytics/query", body).await?,
                global.output,
                false,
            )
        }
    }
}

// JSON for every provider but PostHog, whose query can also be bare HogQL.
fn web_analytics_query_value(text: &str) -> Value {
    match serde_json::from_str::<Value>(text) {
        Ok(value @ Value::Object(_)) => value,
        _ => Value::String(text.trim().to_owned()),
    }
}

fn citation_query(client: &ApiClient, args: &CitationFilterArgs) -> Result<Query> {
    let mut query = project_query(client)?;
    add_filters(&mut query, &args.filters, false);
    query.push_opt("view", args.view.as_deref());
    query.push_opt("query", args.query.as_deref());
    query.push_opt("source_type", args.source_type.as_deref());
    query.push_opt("sentiment", args.sentiment.as_deref());
    query.push_opt("content_gap", args.content_gap.as_deref());
    Ok(query)
}

async fn run_citations(
    client: &ApiClient,
    global: &GlobalArgs,
    command: CitationsCommand,
) -> Result<()> {
    match command {
        CitationsCommand::List(args) => {
            let mut query = citation_query(client, &args.filters)?;
            query.push_opt("order", args.order);
            query.push_opt("direction", Some(args.direction));
            query.push_opt("key", args.key);
            query.push_bool("include_series", args.include_series);
            query.push_bool("inline_only", args.inline_only);
            query.push_opt("site_kind", args.site_kind);
            query.push_opt("owner_type", args.owner_type);
            query.push_opt("page_kind", args.page_kind);
            query.push_opt("authorship", args.authorship);
            list_get(client, global, "/citation_intelligence/groups", query).await
        }
        CitationsCommand::MentionsByDomain { domains, filters } => {
            let mut query = project_query(client)?;
            add_filters(&mut query, &filters, false);
            add_csv_values(&mut query, "domains", &domains);
            print_response(
                client
                    .get("/citation_intelligence/mentions_by_domain", &query)
                    .await?,
                global.output,
                false,
            )
        }
        CitationsCommand::Get {
            url_sha256,
            filters,
            include_series,
        } => {
            let mut query = citation_query(client, &filters)?;
            query.push_bool("include_series", include_series);
            print_response(
                client
                    .get(&format!("/citation_intelligence/urls/{url_sha256}"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        CitationsCommand::Occurrences {
            url_sha256,
            filters,
        } => {
            let query = citation_query(client, &filters)?;
            list_get(
                client,
                global,
                &format!("/citation_intelligence/urls/{url_sha256}/occurrences"),
                query,
            )
            .await
        }
        CitationsCommand::Content { url_sha256 } => {
            let query = project_query(client)?;
            print_response(
                client
                    .get(
                        &format!("/citation_intelligence/urls/{url_sha256}/content"),
                        &query,
                    )
                    .await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_answers(
    client: &ApiClient,
    global: &GlobalArgs,
    command: AnswersCommand,
) -> Result<()> {
    match command {
        AnswersCommand::List(args) => {
            let mut query = project_query(client)?;
            add_filters(&mut query, &args.filters, false);
            add_csv_values(&mut query, "competitors", &args.competitors);
            query.push_opt("query", args.query.as_deref());
            query.push_opt("mention_filter", args.mention_filter.as_deref());
            query.push_opt("citation_filter", args.citation_filter.as_deref());
            query.push_bool("no_result", args.no_result);
            list_get(client, global, "/answers", query).await
        }
        AnswersCommand::Get {
            id,
            include_source_page_details,
        } => {
            let mut query = project_query(client)?;
            query.push_bool("include_source_page_details", include_source_page_details);
            print_response(
                client.get(&format!("/answers/{id}"), &query).await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_sentiments(
    client: &ApiClient,
    global: &GlobalArgs,
    command: SentimentsCommand,
) -> Result<()> {
    match command {
        SentimentsCommand::List(args) => {
            let mut query = project_query(client)?;
            add_filters(&mut query, &args.filters, false);
            query.push_opt("competitor_id", args.competitor_id);
            query.push_bool("brand_only", args.brand_only);
            query.push_opt("analysis", args.analysis);
            list_get(client, global, "/sentiments", query).await
        }
        SentimentsCommand::Topics(args) => {
            let query = sentiment_breakdown_query(client, args)?;
            list_get(client, global, "/reports/sentiment/topics", query).await
        }
        SentimentsCommand::Tags(args) => {
            let query = sentiment_breakdown_query(client, args)?;
            list_get(client, global, "/reports/sentiment/tags", query).await
        }
    }
}

fn sentiment_breakdown_query(client: &ApiClient, args: SentimentBreakdownArgs) -> Result<Query> {
    let mut query = project_query(client)?;
    add_dates(&mut query, &args.dates, true);
    query.push_opt("model", args.model);
    query.push_opt("collection_id", args.collection_id);
    query.push_opt("country_code", args.country_code);
    query.push_opt("location_id", args.location_id);
    query.push_opt("language_code", args.language_code);
    query.push_opt("brand_kind", args.brand_kind);
    query.push_opt("analysis", args.analysis);
    query.push_opt("topic", args.topic);
    query.push_opt("query", args.query);
    query.push_opt("brand", args.brand);
    query.push_opt("sort", args.sort);
    query.push_opt("sort_dir", args.sort_dir);
    Ok(query)
}

async fn run_custom_reports(
    client: &ApiClient,
    global: &GlobalArgs,
    command: CustomReportsCommand,
) -> Result<()> {
    match command {
        CustomReportsCommand::List => {
            let query = project_query(client)?;
            list_get(client, global, "/custom_reports", query).await
        }
        CustomReportsCommand::Get { id } => {
            let query = project_query(client)?;
            print_response(
                client.get(&format!("/custom_reports/{id}"), &query).await?,
                global.output,
                false,
            )
        }
        CustomReportsCommand::Send { id, yes } => {
            confirm_write(
                &format!("Sending custom report {id}"),
                &format!("Email custom report {id} to its recipients now?"),
                "Send cancelled",
                yes,
            )?;
            let body = json!({ "project_id": client.project_id()? });
            print_response(
                client
                    .post(&format!("/custom_reports/{id}/send"), body)
                    .await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_recommendations(
    client: &ApiClient,
    global: &GlobalArgs,
    command: RecommendationsCommand,
) -> Result<()> {
    match command {
        RecommendationsCommand::List {
            recommendation_type,
            status,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("recommendation_type", recommendation_type);
            query.push_opt("status", status);
            list_get(client, global, "/recommendations", query).await
        }
        RecommendationsCommand::Get {
            id,
            item_status,
            resolve_source_refs,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("item_status", item_status);
            query.push((
                "resolve_source_refs".into(),
                resolve_source_refs.to_string(),
            ));
            print_response(
                client
                    .get(&format!("/recommendations/{id}"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        RecommendationsCommand::UpdateItem {
            id,
            item_id,
            status,
            reason,
        } => {
            let mut body = json!({
                "project_id": client.project_id()?,
                "status": status,
            });
            if let Some(reason) = reason {
                body["reason"] = json!(reason);
            }
            print_response(
                client
                    .patch(&format!("/recommendations/{id}/items/{item_id}"), body)
                    .await?,
                global.output,
                false,
            )
        }
        RecommendationsCommand::Launch {
            recommendation_type,
        } => {
            let body = json!({
                "project_id": client.project_id()?,
                "recommendation_type": recommendation_type,
            });
            print_response(
                client.post("/recommendations", body).await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_intelligence_tasks(
    client: &ApiClient,
    global: &GlobalArgs,
    command: IntelligenceTasksCommand,
) -> Result<()> {
    match command {
        IntelligenceTasksCommand::List {
            task_type,
            status,
            archived,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("task_type", task_type);
            query.push_opt("status", status);
            query.push_opt("archived", archived.then_some("true"));
            list_get(client, global, "/intelligence_tasks", query).await
        }
        IntelligenceTasksCommand::Get { id } => {
            let query = project_query(client)?;
            print_response(
                client
                    .get(&format!("/intelligence_tasks/{id}"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        IntelligenceTasksCommand::Create(args) => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "task_type": args.task_type,
                "prompt_id": args.prompt_id,
                "custom_topic": args.custom_topic,
                "user_instructions": args.instructions,
                "output_language_code": args.output_language_code,
                "existing_content": args.existing_content,
                "existing_content_url": args.existing_content_url,
                "product": args.product.as_deref().map(product_object).transpose()?,
                "prompt_ids": (!args.prompt_ids.is_empty()).then_some(args.prompt_ids),
                "markdown": args.markdown_file.as_deref().map(|path| text_file(path, "--markdown-file")).transpose()?,
                "duplicate_of": args.duplicate_of,
                "title": args.title,
                "seo_title": args.seo_title,
                "seo_description": args.seo_description,
            }));
            print_response(
                client.post("/intelligence_tasks", body).await?,
                global.output,
                false,
            )
        }
        IntelligenceTasksCommand::Update {
            id,
            edits,
            result_version,
            title,
            archived,
            published_url,
            published_on,
        } => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "edits": edits.as_deref().map(edits_object).transpose()?,
                "result_version": result_version,
                "title": title,
                "archived": archived,
                "published_url": published_url,
                "published_on": published_on,
            }));
            print_response(
                client
                    .patch(&format!("/intelligence_tasks/{id}"), body)
                    .await?,
                global.output,
                false,
            )
        }
        IntelligenceTasksCommand::Document {
            id,
            version_number,
            versions,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("version", version_number);
            query.push_opt("versions", versions.then_some("true"));
            print_response(
                client
                    .get(&format!("/intelligence_tasks/{id}/document"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        IntelligenceTasksCommand::EditDocument(args) => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "revision": args.revision,
                "markdown": args.markdown_file.as_deref().map(|path| text_file(path, "--markdown-file")).transpose()?,
                "changes": args.changes_file.as_deref().map(|path| json_file(path, "--changes-file")).transpose()?,
                "seo_title": args.seo_title,
                "seo_description": args.seo_description,
                "restore_version": args.restore_version,
                "version_name": args.version_name,
                "version": args.version_number,
            }));
            print_response(
                client
                    .patch(&format!("/intelligence_tasks/{}/document", args.id), body)
                    .await?,
                global.output,
                false,
            )
        }
        IntelligenceTasksCommand::Regenerate {
            id,
            instructions,
            existing_content,
            existing_content_url,
        } => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "user_instructions": instructions,
                "existing_content": existing_content,
                "existing_content_url": existing_content_url,
            }));
            print_response(
                client
                    .post(&format!("/intelligence_tasks/{id}/regenerate"), body)
                    .await?,
                global.output,
                false,
            )
        }
        IntelligenceTasksCommand::Delete { id, yes } => {
            confirm_delete(&format!("GEO Writer task {id}"), yes)?;
            let query = project_query(client)?;
            print_response(
                client
                    .delete(&format!("/intelligence_tasks/{id}"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        IntelligenceTasksCommand::Revert { id } => {
            let body = json!({ "project_id": client.project_id()? });
            print_response(
                client
                    .post(&format!("/intelligence_tasks/{id}/revert"), body)
                    .await?,
                global.output,
                false,
            )
        }
        IntelligenceTasksCommand::SendToCms { id } => {
            let body = json!({ "project_id": client.project_id()? });
            print_response(
                client
                    .post(&format!("/intelligence_tasks/{id}/send_to_cms"), body)
                    .await?,
                global.output,
                false,
            )
        }
    }
}

// The site answers live, at most 50 rows a page, so --all is not offered here:
// fetch_all pages by 100.
async fn run_cms(client: &ApiClient, global: &GlobalArgs, command: CmsCommand) -> Result<()> {
    match command {
        CmsCommand::List {
            content_type,
            status,
            search,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("type", content_type);
            query.push_opt("status", status);
            query.push_opt("search", search);
            add_pagination(&mut query, global);
            print_response(
                client.get("/cms/content", &query).await?,
                global.output,
                true,
            )
        }
        CmsCommand::Get { id, content_type } => {
            let mut query = project_query(client)?;
            query.push_opt("type", content_type);
            print_response(
                client.get(&format!("/cms/content/{id}"), &query).await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_prompts(
    client: &ApiClient,
    global: &GlobalArgs,
    command: PromptsCommand,
) -> Result<()> {
    match command {
        PromptsCommand::Create(args) => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "prompts": args.prompts,
                "country_code": args.country_code,
                "language_code": args.language_code,
                "location_ids": optional_vec(&args.location_ids),
                "include_country": args.include_country,
            }));
            print_response(client.post("/prompts", body).await?, global.output, false)
        }
        PromptsCommand::Import { rows_file } => {
            let rows = json_file(&rows_file, "--rows-file")?;
            if !rows.is_array() {
                return Err(CliError::Usage(
                    "--rows-file must contain a JSON array of rows".into(),
                ));
            }
            let body = json!({ "project_id": client.project_id()?, "rows": rows });
            print_response(
                client.post("/prompts/import", body).await?,
                global.output,
                false,
            )
        }
        PromptsCommand::RemoveTags(args) => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "prompt_ids": args.prompt_ids,
                "tag_ids": optional_vec(&args.tag_ids),
                "tag_names": optional_vec(&args.tag_names),
            }));
            print_response(
                client.post("/prompts/remove_tags", body).await?,
                global.output,
                false,
            )
        }
        PromptsCommand::Generate(args) => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "source": args.source,
                "query": args.query,
                "count": args.count,
                "country_code": args.country_code,
                "language_code": args.language_code,
                "competitor_id": args.competitor_id,
                "search_type": args.search_type,
                "keywords": optional_vec(&args.keywords),
                "source_country_code": args.source_country_code,
                "source_language_code": args.source_language_code,
                "property": args.property,
                "min_words": args.min_words,
                "all_countries": args.all_countries.then_some(true),
            }));
            print_response(
                client.post("/prompt_generations", body).await?,
                global.output,
                false,
            )
        }
        PromptsCommand::Generation { id } => {
            let query = project_query(client)?;
            print_response(
                client
                    .get(&format!("/prompt_generations/{id}"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        PromptsCommand::Suggestions { command } => match command {
            PromptSuggestionsCommand::List { source, status } => {
                let mut query = project_query(client)?;
                query.push_opt("source", source);
                query.push_opt("status", status);
                list_get(client, global, "/suggested_prompts", query).await
            }
            PromptSuggestionsCommand::Accept {
                ids,
                tag_ids,
                tag_names,
                create_missing,
            } => {
                let body = compact_object(json!({
                    "project_id": client.project_id()?,
                    "ids": ids,
                    "tag_ids": optional_vec(&tag_ids),
                    "tag_names": optional_vec(&tag_names),
                    "create_missing": create_missing.then_some(true),
                }));
                print_response(
                    client.post("/suggested_prompts/accept", body).await?,
                    global.output,
                    false,
                )
            }
            PromptSuggestionsCommand::Reject { ids } => {
                let body = json!({ "project_id": client.project_id()?, "ids": ids });
                print_response(
                    client.post("/suggested_prompts/reject", body).await?,
                    global.output,
                    false,
                )
            }
        },
        PromptsCommand::AssignTags(args) => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "prompt_ids": args.prompt_ids,
                "tag_ids": optional_vec(&args.tag_ids),
                "tag_names": optional_vec(&args.tag_names),
                "create_missing": args.create_missing,
            }));
            print_response(
                client.post("/prompts/assign_tags", body).await?,
                global.output,
                false,
            )
        }
        PromptsCommand::Update {
            id,
            prompt_type,
            brand_kind,
        } => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "prompt_type": prompt_type,
                "brand_kind": brand_kind,
            }));
            print_response(
                client.patch(&format!("/prompts/{id}"), body).await?,
                global.output,
                false,
            )
        }
        PromptsCommand::Delete { id, yes } => {
            confirm_delete(&format!("prompt {id}"), yes)?;
            let query = project_query(client)?;
            print_response(
                client.delete(&format!("/prompts/{id}"), &query).await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_competitors(
    client: &ApiClient,
    global: &GlobalArgs,
    command: CompetitorsCommand,
) -> Result<()> {
    match command {
        CompetitorsCommand::Suggestions {
            basis,
            query: search,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("basis", basis);
            query.push_opt("query", search);
            list_get(client, global, "/competitors/suggestions", query).await
        }
        CompetitorsCommand::Content {
            range,
            from,
            to,
            competitor_id,
            cited,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("range", range);
            query.push_opt("from", from);
            query.push_opt("to", to);
            query.push_opt("competitor_id", competitor_id);
            query.push_opt("cited", cited);
            list_get(client, global, "/competitors/content", query).await
        }
        CompetitorsCommand::Create(args) => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "brand_name": args.brand_name,
                "domain": args.domain,
                "matching_names": optional_vec(&args.matching_names),
            }));
            print_response(
                client.post("/competitors", body).await?,
                global.output,
                false,
            )
        }
        CompetitorsCommand::Update(args) => {
            if args.brand_name.is_none() && args.matching_names.is_empty() && args.color.is_none() {
                return Err(CliError::Usage(
                    "Provide --brand-name, --matching-names, or --color".into(),
                ));
            }
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "brand_name": args.brand_name,
                "matching_names": optional_vec(&args.matching_names),
                "color": args.color,
            }));
            print_response(
                client
                    .patch(&format!("/competitors/{}", args.id), body)
                    .await?,
                global.output,
                false,
            )
        }
        CompetitorsCommand::Delete { id, yes } => {
            confirm_delete(&format!("competitor {id}"), yes)?;
            let query = project_query(client)?;
            print_response(
                client.delete(&format!("/competitors/{id}"), &query).await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_projects(
    client: &ApiClient,
    global: &GlobalArgs,
    command: ProjectsCommand,
) -> Result<()> {
    match command {
        ProjectsCommand::Create(args) => {
            let body = compact_object(json!({
                "website_url": args.website_url,
                "name": args.name,
                "main_country": args.main_country,
                "main_language": args.main_language,
                "brand_name": args.brand_name,
                "description": args.description,
                "industry": optional_vec(&args.industry),
                "business_model": args.business_model,
                "target_audience": args.target_audience,
                "brand_voice": args.brand_voice,
                "goals": args.goals,
                "primary_products": optional_vec(&args.primary_products),
                "matching_names": optional_vec(&args.matching_names),
                "prompts": optional_vec(&args.prompts),
                "competitors": optional_vec(&args.competitors),
                "external_identifier": args.external_identifier,
                "execute_prompts_immediately": !args.defer_execution,
                "pitch": args.pitch.then_some(true),
            }));
            print_response(client.post("/projects", body).await?, global.output, false)
        }
        ProjectsCommand::Update(args) => {
            let mut body = compact_object(json!({
                "brand_name": args.brand_name,
                "description": args.description,
                "industry": args.industry,
                "business_model": args.business_model,
                "target_audience": args.target_audience,
                "brand_voice": args.brand_voice,
                "goals": args.goals,
                "primary_products": optional_vec(&args.primary_products),
                "matching_names": optional_vec(&args.matching_names),
                "additional_owned_domains": if args.clear_additional_owned_domains {
                    json!([])
                } else {
                    optional_vec(&args.additional_owned_domains)
                },
                "prompt_limit": args.prompt_limit,
            }));
            if args.clear_prompt_limit
                && let Some(fields) = body.as_object_mut()
            {
                fields.insert("prompt_limit".into(), Value::Null);
            }
            if args.convert_pitch {
                if body.as_object().is_some_and(|fields| !fields.is_empty()) {
                    return Err(CliError::Usage(
                        "--convert-pitch is sent on its own, without other fields".into(),
                    ));
                }
                body = json!({ "pitch": false });
            }
            if body.as_object().is_none_or(|fields| fields.is_empty()) {
                return Err(CliError::Usage(
                    "Provide at least one profile field (--brand-name, --description, --industry, --business-model, --target-audience, --brand-voice, --goals, --primary-products, --matching-names, --additional-owned-domains, --clear-additional-owned-domains, --prompt-limit, --clear-prompt-limit) or --convert-pitch".into(),
                ));
            }
            print_response(
                client
                    .patch(&format!("/projects/{}", args.id), body)
                    .await?,
                global.output,
                false,
            )
        }
        ProjectsCommand::DraftStart(args) => {
            let body = json!({
                "website_url": args.website_url,
                "main_country": args.main_country,
                "main_language": args.main_language,
                "suggest": !args.no_suggest,
            });
            print_response(
                client.post("/project_drafts", body).await?,
                global.output,
                false,
            )
        }
        ProjectsCommand::DraftGet {
            id,
            include_suggestions,
        } => {
            let query = vec![(
                "include_suggestions".into(),
                include_suggestions.to_string(),
            )];
            print_response(
                client.get(&format!("/project_drafts/{id}"), &query).await?,
                global.output,
                false,
            )
        }
        ProjectsCommand::DraftStep { id, step, payload } => {
            let mut body: Value = serde_json::from_str(&payload).map_err(|error| {
                CliError::Usage(format!("--payload must be a JSON object: {error}"))
            })?;
            let object = body
                .as_object_mut()
                .ok_or_else(|| CliError::Usage("--payload must be a JSON object".into()))?;
            object.insert("step".into(), Value::String(step));
            print_response(
                client.patch(&format!("/project_drafts/{id}"), body).await?,
                global.output,
                false,
            )
        }
        ProjectsCommand::OwnedMedia { id } => print_response(
            client
                .get(&format!("/projects/{id}/owned_media"), &Vec::new())
                .await?,
            global.output,
            false,
        ),
        ProjectsCommand::Delete { id, yes } => {
            confirm_delete(&format!("project {id} and all of its data"), yes)?;
            print_response(
                client
                    .delete(&format!("/projects/{id}"), &Vec::new())
                    .await?,
                global.output,
                false,
            )
        }
        ProjectsCommand::OwnedMediaUpdate { id, payload } => {
            let body: Value = serde_json::from_str(&payload).map_err(|error| {
                CliError::Usage(format!("--payload must be a JSON object: {error}"))
            })?;
            if body.as_object().is_none_or(|fields| fields.is_empty()) {
                return Err(CliError::Usage(
                    "--payload must be a JSON object with at least one owned-media field".into(),
                ));
            }
            print_response(
                client
                    .patch(&format!("/projects/{id}/owned_media"), body)
                    .await?,
                global.output,
                false,
            )
        }
        ProjectsCommand::DraftFinalize {
            id,
            defer_execution,
        } => {
            let body = if defer_execution {
                json!({"execute_prompts_immediately": false})
            } else {
                json!({})
            };
            print_response(
                client
                    .post(&format!("/project_drafts/{id}/finalize"), body)
                    .await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_locations(
    client: &ApiClient,
    global: &GlobalArgs,
    command: LocationsCommand,
) -> Result<()> {
    match command {
        LocationsCommand::List { country_code } => {
            let mut query = project_query(client)?;
            query.push_opt("country_code", country_code.as_deref());
            print_response(
                client.get("/dimensions/locations", &query).await?,
                global.output,
                false,
            )
        }
        LocationsCommand::Lookup {
            query: place_query,
            country_code,
        } => {
            let mut query = project_query(client)?;
            query.push(("query".into(), place_query));
            query.push_opt("country_code", country_code.as_deref());
            print_response(
                client.get("/locations/lookup", &query).await?,
                global.output,
                false,
            )
        }
        LocationsCommand::Create(args) => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "query": args.query,
                "label": args.label,
                "kind": args.kind,
                "latitude": args.latitude,
                "longitude": args.longitude,
                "country_code": args.country_code,
                "region": args.region,
                "city": args.city,
                "district": args.district,
                "postal_code": args.postal_code,
                "timezone": args.timezone,
            }));
            print_response(client.post("/locations", body).await?, global.output, false)
        }
        LocationsCommand::Update { id, label } => {
            let body = json!({
                "project_id": client.project_id()?,
                "label": label,
            });
            print_response(
                client.patch(&format!("/locations/{id}"), body).await?,
                global.output,
                false,
            )
        }
        LocationsCommand::Delete {
            id,
            delete_prompts,
            yes,
        } => {
            confirm_delete(&format!("location {id}"), yes)?;
            let mut query = project_query(client)?;
            query.push_bool("delete_prompts", delete_prompts);
            print_response(
                client.delete(&format!("/locations/{id}"), &query).await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_collections(
    client: &ApiClient,
    global: &GlobalArgs,
    command: CollectionsCommand,
) -> Result<()> {
    match command {
        CollectionsCommand::Create(args) => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "name": args.name,
                "description": args.description,
                "prompt_ids": optional_vec(&args.prompt_ids),
            }));
            print_response(
                client.post("/collections", body).await?,
                global.output,
                false,
            )
        }
        CollectionsCommand::Update(args) => {
            if args.name.is_none() && args.description.is_none() {
                return Err(CliError::Usage("Provide --name or --description".into()));
            }
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "name": args.name,
                "description": args.description,
            }));
            print_response(
                client
                    .patch(&format!("/collections/{}", args.id), body)
                    .await?,
                global.output,
                false,
            )
        }
        CollectionsCommand::Delete { id, yes } => {
            confirm_delete(&format!("collection {id}"), yes)?;
            let query = project_query(client)?;
            print_response(
                client.delete(&format!("/collections/{id}"), &query).await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_annotations(
    client: &ApiClient,
    global: &GlobalArgs,
    command: AnnotationsCommand,
) -> Result<()> {
    match command {
        AnnotationsCommand::List(args) => {
            let mut query = project_query(client)?;
            query.push_opt("from", args.from);
            query.push_opt("to", args.to);
            query.push_opt("annotation_category_id", args.category_id);
            list_get(client, global, "/annotations", query).await
        }
        AnnotationsCommand::Create(args) => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "title": args.title,
                "description": args.description,
                "color": args.color,
                "annotation_date": args.date,
                "annotation_category_id": args.category_id,
            }));
            print_response(
                client.post("/annotations", body).await?,
                global.output,
                false,
            )
        }
        AnnotationsCommand::Update(args) => {
            if args.title.is_none()
                && args.description.is_none()
                && args.color.is_none()
                && args.date.is_none()
                && args.category_id.is_none()
            {
                return Err(CliError::Usage(
                    "Provide at least one annotation field to update".into(),
                ));
            }
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "title": args.title,
                "description": args.description,
                "color": args.color,
                "annotation_date": args.date,
                "annotation_category_id": args.category_id,
            }));
            print_response(
                client
                    .patch(&format!("/annotations/{}", args.id), body)
                    .await?,
                global.output,
                false,
            )
        }
        AnnotationsCommand::Delete { id, yes } => {
            confirm_delete(&format!("annotation {id}"), yes)?;
            let query = project_query(client)?;
            print_response(
                client.delete(&format!("/annotations/{id}"), &query).await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_agent_traffic(
    client: &ApiClient,
    global: &GlobalArgs,
    command: AgentTrafficCommand,
) -> Result<()> {
    match command {
        AgentTrafficCommand::Urls(args) => {
            let mut query = project_query(client)?;
            add_agent_traffic_filters(&mut query, &args.filters);
            query.push_opt("view", args.view.as_deref());
            query.push_opt("segment", args.segment.as_deref());
            query.push_opt("sort", args.sort.as_deref());
            query.push_opt("sort_dir", args.sort_dir.as_deref());
            list_get(client, global, "/agent_traffic/urls", query).await
        }
        AgentTrafficCommand::Segments(args) => {
            let mut query = project_query(client)?;
            add_agent_traffic_filters(&mut query, &args.filters);
            print_response(
                client.get("/agent_traffic/segments", &query).await?,
                global.output,
                true,
            )
        }
        AgentTrafficCommand::Referrals(args) => {
            let mut query = project_query(client)?;
            add_dates(&mut query, &args.dates, true);
            query.push_opt("dimension", args.dimension.as_deref());
            query.push_opt("segment", args.segment.as_deref());
            print_response(
                client.get("/agent_traffic/referrals", &query).await?,
                global.output,
                true,
            )
        }
        AgentTrafficCommand::Diagnostics(args) => {
            let mut query = project_query(client)?;
            add_dates(&mut query, &args.dates, true);
            query.push_opt("bot", args.bot.as_deref());
            query.push_opt("bot_category", args.bot_category.as_deref());
            query.push_opt("host", args.host.as_deref());
            query.push_opt("dimension", args.dimension.as_deref());
            query.push_opt("segment", args.segment.as_deref());
            query.push_bool("verified_only", args.verified_only);
            query.push_opt("granularity", args.granularity.as_deref());
            print_response(
                client.get("/agent_traffic/diagnostics", &query).await?,
                global.output,
                false,
            )
        }
        AgentTrafficCommand::Export(args) => {
            let project_id = client.project_id()?;
            let body = compact_object(json!({
                "project_id": project_id,
                "dataset": args.dataset,
                "file_format": args.file_format,
                "range": args.filters.dates.range,
                "from": args.filters.dates.from,
                "to": args.filters.dates.to,
                "bot": args.filters.bot,
                "company": args.filters.company,
                "bot_category": args.bot_category,
                "host": args.filters.host,
                "path": args.filters.path,
                "path_match": args.filters.path_match,
                "status": args.filters.status,
                "dimension": args.filters.dimension,
                "segment": args.segment,
                "verified_only": args.filters.verified_only.then_some(true),
                "active_pages_only": args.filters.active_pages_only.then_some(true),
                "inline": args.inline.then_some(true),
            }));
            print_response(
                client.post("/agent_traffic/exports", body).await?,
                global.output,
                false,
            )
        }
        AgentTrafficCommand::ExportStatus { export_id } => {
            let query = project_query(client)?;
            print_response(
                client
                    .get(&format!("/agent_traffic/exports/{export_id}"), &query)
                    .await?,
                global.output,
                false,
            )
        }
    }
}

fn add_agent_traffic_filters(query: &mut Query, filters: &AgentTrafficFilterArgs) {
    add_dates(query, &filters.dates, true);
    query.push_opt("bot", filters.bot.as_deref());
    query.push_opt("company", filters.company.as_deref());
    query.push_opt("host", filters.host.as_deref());
    query.push_opt("path", filters.path.as_deref());
    query.push_opt("path_match", filters.path_match.as_deref());
    query.push_opt("status", filters.status.as_deref());
    query.push_opt("dimension", filters.dimension.as_deref());
    query.push_bool("verified_only", filters.verified_only);
    query.push_bool("active_pages_only", filters.active_pages_only);
}

async fn run_url_segmentations(
    client: &ApiClient,
    global: &GlobalArgs,
    command: UrlSegmentationsCommand,
) -> Result<()> {
    match command {
        UrlSegmentationsCommand::List => {
            let query = project_query(client)?;
            print_response(
                client.get("/url_segmentations", &query).await?,
                global.output,
                true,
            )
        }
        UrlSegmentationsCommand::Preview(args) => {
            let rules = read_rules_file(args.rules_file.as_deref())?;
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "dsl_source": args.dsl_source,
                "rules": rules,
                "strip_www": args.strip_www,
                "other_label": args.other_label,
                "suggest_unmatched": args.suggest_unmatched,
            }));
            print_response(
                client.post("/url_segmentations/preview", body).await?,
                global.output,
                false,
            )
        }
        UrlSegmentationsCommand::Create(args) => {
            let rules = read_rules_file(args.rules_file.as_deref())?;
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "name": args.name,
                "slug": args.slug,
                "dsl_source": args.dsl_source,
                "rules": rules,
                "strip_www": args.strip_www,
                "other_label": args.other_label,
            }));
            print_response(
                client.post("/url_segmentations", body).await?,
                global.output,
                false,
            )
        }
        UrlSegmentationsCommand::Update(args) => {
            let rules = read_rules_file(args.rules_file.as_deref())?;
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "name": args.name,
                "dsl_source": args.dsl_source,
                "rules": rules,
                "strip_www": args.strip_www,
                "other_label": args.other_label,
            }));
            print_response(
                client
                    .patch(&format!("/url_segmentations/{}", args.id), body)
                    .await?,
                global.output,
                false,
            )
        }
        UrlSegmentationsCommand::Delete { id, yes } => {
            confirm_delete(&format!("URL segmentation {id}"), yes)?;
            let query = project_query(client)?;
            print_response(
                client
                    .delete(&format!("/url_segmentations/{id}"), &query)
                    .await?,
                global.output,
                false,
            )
        }
    }
}

fn read_rules_file(path: Option<&str>) -> Result<Option<Value>> {
    let Some(path) = path else {
        return Ok(None);
    };
    let raw = std::fs::read_to_string(path)
        .map_err(|err| CliError::Usage(format!("Could not read rules file {path}: {err}")))?;
    let parsed: Value = serde_json::from_str(&raw)
        .map_err(|err| CliError::Usage(format!("Invalid JSON in rules file {path}: {err}")))?;
    Ok(Some(parsed))
}

async fn run_url_lists(
    client: &ApiClient,
    global: &GlobalArgs,
    command: UrlListsCommand,
) -> Result<()> {
    match command {
        UrlListsCommand::List(args) => {
            let mut query = project_query(client)?;
            add_url_list_filters(&mut query, &args);
            // Not list_get: this endpoint is not paginated, so --all would request page 1 forever.
            print_response(client.get("/url_lists", &query).await?, global.output, true)
        }
        UrlListsCommand::Get(args) => {
            let mut query = project_query(client)?;
            query.push_opt("status", args.status.as_deref());
            query.push_opt("order", args.order.as_deref());
            query.push_opt("direction", args.direction.as_deref());
            add_url_list_filters(&mut query, &args.filters);
            add_pagination(&mut query, global);
            print_response(
                client
                    .get(&format!("/url_lists/{}", args.id), &query)
                    .await?,
                global.output,
                false,
            )
        }
        UrlListsCommand::Create(args) => {
            let entries = url_list_entries(&args.entries)?;
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "name": args.name,
                "description": args.description,
                "currency": args.currency,
                "entries": optional_vec(&entries),
                "match_type": args.entries.match_type,
            }));
            print_response(client.post("/url_lists", body).await?, global.output, false)
        }
        UrlListsCommand::Update(args) => {
            if args.name.is_none() && args.description.is_none() && args.currency.is_none() {
                return Err(CliError::Usage(
                    "Provide at least one URL list field to update".into(),
                ));
            }
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "name": args.name,
                "description": args.description,
                "currency": args.currency,
            }));
            print_response(
                client
                    .patch(&format!("/url_lists/{}", args.id), body)
                    .await?,
                global.output,
                false,
            )
        }
        UrlListsCommand::Delete { id, yes } => {
            confirm_delete(&format!("URL list {id}"), yes)?;
            let query = project_query(client)?;
            print_response(
                client.delete(&format!("/url_lists/{id}"), &query).await?,
                global.output,
                false,
            )
        }
        UrlListsCommand::AddEntries(args) => {
            let entries = url_list_entries(&args.entries)?;
            if entries.is_empty() {
                return Err(CliError::Usage(
                    "Provide at least one entry with --entry or --entries-file".into(),
                ));
            }
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "entries": entries,
                "match_type": args.entries.match_type,
            }));
            print_response(
                client
                    .post(&format!("/url_lists/{}/entries", args.id), body)
                    .await?,
                global.output,
                false,
            )
        }
        UrlListsCommand::RemoveEntries(args) => {
            if args.entry_ids.is_empty() && args.values.is_empty() {
                return Err(CliError::Usage(
                    "Provide the entries to remove with --entry-ids or --value".into(),
                ));
            }
            confirm_write(
                &format!("Removing entries from URL list {}", args.id),
                &format!(
                    "Remove these entries from URL list {}? This cannot be undone",
                    args.id
                ),
                "Remove cancelled",
                args.yes,
            )?;
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "entry_ids": optional_vec(&args.entry_ids),
                "values": optional_vec(&args.values),
            }));
            print_response(
                client
                    .post(&format!("/url_lists/{}/entries/remove", args.id), body)
                    .await?,
                global.output,
                false,
            )
        }
    }
}

fn url_list_entries(args: &UrlListEntryArgs) -> Result<Vec<Value>> {
    let mut entries = match &args.entries_file {
        Some(path) => match json_file(path, "--entries-file")? {
            Value::Array(rows) => rows,
            _ => {
                return Err(CliError::Usage(
                    "--entries-file must contain a JSON array of entries".into(),
                ));
            }
        },
        None => Vec::new(),
    };
    entries.extend(args.values.iter().cloned().map(Value::String));
    Ok(entries)
}

async fn run_reports(
    client: &ApiClient,
    global: &GlobalArgs,
    command: ReportsCommand,
) -> Result<()> {
    match command {
        ReportsCommand::TechnicalGeo {
            url,
            country_code,
            output_language_code,
        } => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "url": url,
                "country_code": country_code,
                "output_language_code": output_language_code,
            }));
            print_response(
                client.post("/technical_geo_reports", body).await?,
                global.output,
                false,
            )
        }
        ReportsCommand::TechnicalGeoList {
            report_type,
            status,
            batch_id,
        } => {
            let mut query = project_query(client)?;
            query.push(("report_type".into(), report_type));
            query.push_opt("status", status);
            query.push_opt("batch_id", batch_id);
            list_get(client, global, "/technical_geo_reports", query).await
        }
        ReportsCommand::TechnicalGeoGet { id, report_type } => {
            let mut query = project_query(client)?;
            query.push(("report_type".into(), report_type));
            print_response(
                client
                    .get(&format!("/technical_geo_reports/{id}"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        ReportsCommand::TechnicalGeoUpdateContent {
            id,
            report_type,
            content_version,
            edits,
        } => {
            let body = json!({
                "project_id": client.project_id()?,
                "report_type": report_type,
                "content_version": content_version,
                "edits": edits_object(&edits)?,
            });
            print_response(
                client
                    .patch(&format!("/technical_geo_reports/{id}/content"), body)
                    .await?,
                global.output,
                false,
            )
        }
        ReportsCommand::TechnicalGeoRevertContent { id, report_type } => {
            let body = json!({
                "project_id": client.project_id()?,
                "report_type": report_type,
            });
            print_response(
                client
                    .post(&format!("/technical_geo_reports/{id}/revert_content"), body)
                    .await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_geo_audits(
    client: &ApiClient,
    global: &GlobalArgs,
    command: GeoAuditsCommand,
) -> Result<()> {
    match command {
        GeoAuditsCommand::List {
            audit_type,
            status,
            cadence,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("audit_type", audit_type);
            query.push_opt("status", status);
            query.push_opt("cadence", cadence);
            list_get(client, global, "/geo_audits", query).await
        }
        GeoAuditsCommand::Get { id } => {
            let query = project_query(client)?;
            print_response(
                client.get(&format!("/geo_audits/{id}"), &query).await?,
                global.output,
                false,
            )
        }
        GeoAuditsCommand::Create(args) => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "target": args.target,
                "audit_types": args.audit_types,
                "cadence": args.cadence,
            }));
            print_response(
                client.post("/geo_audits", body).await?,
                global.output,
                false,
            )
        }
        GeoAuditsCommand::Update(args) => {
            if args.cadence.is_none()
                && args.schedule_day.is_none()
                && args.schedule_hour.is_none()
                && args.status.is_none()
                && args.email_alerts.is_none()
            {
                return Err(CliError::Usage(
                    "Provide at least one GEO audit field to update".into(),
                ));
            }
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "cadence": args.cadence,
                "schedule_day": args.schedule_day,
                "schedule_hour": args.schedule_hour,
                "status": args.status,
                "email_alerts": args.email_alerts,
            }));
            print_response(
                client
                    .patch(&format!("/geo_audits/{}", args.id), body)
                    .await?,
                global.output,
                false,
            )
        }
        GeoAuditsCommand::Delete { id, yes } => {
            confirm_archive(&format!("GEO audit {id}"), yes)?;
            let query = project_query(client)?;
            print_response(
                client.delete(&format!("/geo_audits/{id}"), &query).await?,
                global.output,
                false,
            )
        }
        GeoAuditsCommand::Compare {
            id,
            from_run,
            to_run,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("from_run", from_run);
            query.push_opt("to_run", to_run);
            print_response(
                client
                    .get(&format!("/geo_audits/{id}/comparison"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        GeoAuditsCommand::Runs { command } => match command {
            GeoAuditRunsCommand::List { geo_audit_id } => {
                let query = project_query(client)?;
                list_get(
                    client,
                    global,
                    &format!("/geo_audits/{geo_audit_id}/runs"),
                    query,
                )
                .await
            }
            GeoAuditRunsCommand::Start { geo_audit_id } => {
                let body = json!({ "project_id": client.project_id()? });
                print_response(
                    client
                        .post(&format!("/geo_audits/{geo_audit_id}/runs"), body)
                        .await?,
                    global.output,
                    false,
                )
            }
            GeoAuditRunsCommand::Get {
                geo_audit_id,
                sequence,
            } => {
                let query = project_query(client)?;
                print_response(
                    client
                        .get(
                            &format!("/geo_audits/{geo_audit_id}/runs/{sequence}"),
                            &query,
                        )
                        .await?,
                    global.output,
                    false,
                )
            }
            GeoAuditRunsCommand::Findings {
                geo_audit_id,
                sequence,
            } => {
                let query = project_query(client)?;
                list_get(
                    client,
                    global,
                    &format!("/geo_audits/{geo_audit_id}/runs/{sequence}/findings"),
                    query,
                )
                .await
            }
        },
        GeoAuditsCommand::Issues { command } => match command {
            GeoAuditIssuesCommand::List {
                geo_audit_id,
                state,
            } => {
                let mut query = project_query(client)?;
                query.push_opt("state", state);
                list_get(
                    client,
                    global,
                    &format!("/geo_audits/{geo_audit_id}/issues"),
                    query,
                )
                .await
            }
            GeoAuditIssuesCommand::Update {
                geo_audit_id,
                id,
                accepted,
            } => {
                let body = json!({
                    "project_id": client.project_id()?,
                    "accepted": accepted,
                });
                print_response(
                    client
                        .patch(&format!("/geo_audits/{geo_audit_id}/issues/{id}"), body)
                        .await?,
                    global.output,
                    false,
                )
            }
        },
        GeoAuditsCommand::Alerts { audit_id } => {
            let mut query = project_query(client)?;
            query.push_opt("audit_id", audit_id);
            list_get(client, global, "/geo_alerts", query).await
        }
    }
}

async fn run_agent_readiness(
    client: &ApiClient,
    global: &GlobalArgs,
    command: AgentReadinessCommand,
) -> Result<()> {
    match command {
        AgentReadinessCommand::Get {
            include_checks,
            level,
            status,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("include_checks", include_checks);
            query.push_opt("level", level);
            query.push_opt("status", status);
            print_response(
                client.get("/agent_readiness", &query).await?,
                global.output,
                false,
            )
        }
        AgentReadinessCommand::Scan => {
            let body = json!({ "project_id": client.project_id()? });
            print_response(
                client.post("/agent_readiness/scan", body).await?,
                global.output,
                false,
            )
        }
        AgentReadinessCommand::Pages { source, status } => {
            let mut query = project_query(client)?;
            query.push_opt("source", source);
            query.push_opt("status", status);
            list_get(client, global, "/agent_readiness/pages", query).await
        }
        AgentReadinessCommand::CheckUrl { url } => {
            let body = json!({
                "project_id": client.project_id()?,
                "url": url,
            });
            print_response(
                client.post("/agent_readiness/check_url", body).await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_agent_simulations(
    client: &ApiClient,
    global: &GlobalArgs,
    command: AgentSimulationsCommand,
) -> Result<()> {
    match command {
        AgentSimulationsCommand::List {
            status,
            outcome,
            agent_profile,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("status", status);
            query.push_opt("outcome", outcome);
            query.push_opt("agent_profile", agent_profile);
            list_get(client, global, "/agent_simulations", query).await
        }
        AgentSimulationsCommand::Get { id } => {
            let query = project_query(client)?;
            print_response(
                client
                    .get(&format!("/agent_simulations/{id}"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        AgentSimulationsCommand::Run {
            goal_prompt,
            target_url,
            agent_profile,
            access_mode,
            mode,
        } => {
            let body = compact_object(json!({
                "project_id": client.project_id()?,
                "goal_prompt": goal_prompt,
                "target_url": target_url,
                "agent_profile": agent_profile,
                "access_mode": access_mode,
                "mode": mode,
            }));
            print_response(
                client.post("/agent_simulations", body).await?,
                global.output,
                false,
            )
        }
    }
}

fn edits_object(raw: &str) -> Result<Value> {
    let edits: Value = serde_json::from_str(raw)
        .map_err(|error| CliError::Usage(format!("--edits must be a JSON object: {error}")))?;
    if !edits.is_object() {
        return Err(CliError::Usage("--edits must be a JSON object".into()));
    }
    Ok(edits)
}

fn product_object(raw: &str) -> Result<Value> {
    let product: Value = serde_json::from_str(raw)
        .map_err(|error| CliError::Usage(format!("--product must be a JSON object: {error}")))?;
    if !product.is_object() {
        return Err(CliError::Usage("--product must be a JSON object".into()));
    }
    Ok(product)
}

fn text_file(path: &str, flag: &str) -> Result<String> {
    fs::read_to_string(path)
        .map_err(|error| CliError::Usage(format!("{flag}: cannot read {path}: {error}")))
}

fn json_file(path: &str, flag: &str) -> Result<Value> {
    serde_json::from_str(&text_file(path, flag)?)
        .map_err(|error| CliError::Usage(format!("{flag} must contain JSON: {error}")))
}

async fn run_team(client: &ApiClient, global: &GlobalArgs, command: TeamCommand) -> Result<()> {
    match command {
        TeamCommand::Members => list_get(client, global, "/team_members", Query::new()).await,
        TeamCommand::Invitations => {
            list_get(client, global, "/team_invitations", Query::new()).await
        }
        TeamCommand::Invite(args) => {
            let mut body = json!({ "email": args.email });
            if args.all_projects {
                body["all_projects"] = json!(true);
            } else {
                body["project_ids"] = json!(args.project_ids);
            }
            if let Some(role) = args.permission_role {
                body["permission_role"] = json!(role);
            }
            if let Some(id) = args.account_role_id {
                body["account_role_id"] = json!(id);
            }
            if let Some(raw) = args.permissions {
                body["permissions"] = permissions_object(&raw)?;
            }
            if args.account_admin {
                body["account_admin"] = json!(true);
            }
            if args.billing_access {
                body["billing_access"] = json!(true);
            }
            print_response(
                client.post("/team_invitations", body).await?,
                global.output,
                false,
            )
        }
        TeamCommand::Revoke { id, yes } => {
            confirm_write(
                &format!("Revoking invitation {id}"),
                &format!("Revoke invitation {id}? Its link stops working"),
                "Revoke cancelled",
                yes,
            )?;
            print_response(
                client
                    .delete(&format!("/team_invitations/{id}"), &Vec::new())
                    .await?,
                global.output,
                false,
            )
        }
        TeamCommand::Remove { id, yes } => {
            confirm_delete(&format!("team member {id}"), yes)?;
            print_response(
                client
                    .delete(&format!("/team_members/{id}"), &Vec::new())
                    .await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_api_keys(
    client: &ApiClient,
    global: &GlobalArgs,
    command: ApiKeysCommand,
) -> Result<()> {
    match command {
        ApiKeysCommand::List => list_get(client, global, "/api_keys", Query::new()).await,
        ApiKeysCommand::Create(args) => {
            let mut body = json!({ "name": args.name, "project_ids": args.project_ids });
            if let Some(scope) = args.scope {
                body["scope"] = json!(scope);
            }
            print_response(client.post("/api_keys", body).await?, global.output, false)
        }
        ApiKeysCommand::Revoke { id, yes } => {
            confirm_write(
                &format!("Revoking API key {id}"),
                &format!("Revoke API key {id}? It stops working immediately"),
                "Revoke cancelled",
                yes,
            )?;
            print_response(
                client
                    .delete(&format!("/api_keys/{id}"), &Vec::new())
                    .await?,
                global.output,
                false,
            )
        }
    }
}

fn permissions_object(raw: &str) -> Result<Value> {
    let permissions: Value = serde_json::from_str(raw).map_err(|error| {
        CliError::Usage(format!("--permissions must be a JSON object: {error}"))
    })?;
    if !permissions.is_object() {
        return Err(CliError::Usage(
            "--permissions must be a JSON object".into(),
        ));
    }
    Ok(permissions)
}

async fn run_store(client: &ApiClient, global: &GlobalArgs, command: StoreCommand) -> Result<()> {
    match command {
        StoreCommand::Connection { domain, platform } => {
            let mut query = Query::new();
            query.push_opt("platform", Some(platform));
            query.push_opt("domain", Some(domain));
            print_response(
                client.get("/store_connection", &query).await?,
                global.output,
                false,
            )
        }
        StoreCommand::Orders { platform, from, to } => {
            let mut query = project_query(client)?;
            query.push_opt("platform", Some(platform));
            query.push_opt("from", from);
            query.push_opt("to", to);
            print_response(
                client.get("/ai_orders", &query).await?,
                global.output,
                false,
            )
        }
        StoreCommand::PushOrders { file } => {
            let mut body = json_file(&file, "--file")?;
            let Some(object) = body.as_object_mut() else {
                return Err(CliError::Usage("--file must contain a JSON object".into()));
            };
            if !object.contains_key("project_id") {
                object.insert("project_id".into(), json!(client.project_id()?));
            }
            print_response(client.put("/ai_orders", body).await?, global.output, false)
        }
        StoreCommand::Suggestions { command } => match command {
            StoreSuggestionsCommand::List {
                status,
                product_external_id,
            } => {
                let mut query = project_query(client)?;
                query.push_opt("status", status);
                query.push_opt("product_external_id", product_external_id);
                list_get(client, global, "/catalog_prompt_suggestions", query).await
            }
            StoreSuggestionsCommand::Create {
                products_file,
                platform,
                country_code,
                language_code,
            } => {
                let products = json_file(&products_file, "--products-file")?;
                if !products.is_array() {
                    return Err(CliError::Usage(
                        "--products-file must contain a JSON array of products".into(),
                    ));
                }
                let body = compact_object(json!({
                    "project_id": client.project_id()?,
                    "platform": platform,
                    "country_code": country_code,
                    "language_code": language_code,
                    "products": products,
                }));
                print_response(
                    client.post("/catalog_prompt_suggestions", body).await?,
                    global.output,
                    false,
                )
            }
            StoreSuggestionsCommand::Accept { ids } => {
                let body = json!({ "project_id": client.project_id()?, "ids": ids });
                print_response(
                    client
                        .post("/catalog_prompt_suggestions/accept", body)
                        .await?,
                    global.output,
                    false,
                )
            }
            StoreSuggestionsCommand::Reject { ids } => {
                let body = json!({ "project_id": client.project_id()?, "ids": ids });
                print_response(
                    client
                        .post("/catalog_prompt_suggestions/reject", body)
                        .await?,
                    global.output,
                    false,
                )
            }
        },
    }
}

async fn run_webhooks(
    client: &ApiClient,
    global: &GlobalArgs,
    command: WebhooksCommand,
) -> Result<()> {
    match command {
        WebhooksCommand::List => {
            let mut query = Query::new();
            query.push_opt("project_id", global.project_id);
            list_get(client, global, "/webhooks", query).await
        }
        WebhooksCommand::Create {
            event_type,
            target_url,
        } => {
            let body = json!({
                "project_id": client.project_id()?,
                "event_type": event_type,
                "target_url": target_url,
            });
            print_response(client.post("/webhooks", body).await?, global.output, false)
        }
        WebhooksCommand::Delete { id, yes } => {
            confirm_delete(&format!("webhook {id}"), yes)?;
            print_response(
                client
                    .delete(&format!("/webhooks/{id}"), &Vec::new())
                    .await?,
                global.output,
                false,
            )
        }
        WebhooksCommand::Sample { event_type } => {
            let query = project_query(client)?;
            print_response(
                client
                    .get(&format!("/webhooks/sample/{event_type}"), &query)
                    .await?,
                global.output,
                false,
            )
        }
    }
}

async fn run_on_demand(
    client: &ApiClient,
    global: &GlobalArgs,
    command: OnDemandCommand,
) -> Result<()> {
    match command {
        OnDemandCommand::Credits => print_response(
            client.get("/on_demand/credits", &Vec::new()).await?,
            global.output,
            false,
        ),
        OnDemandCommand::List { status } => {
            let mut query = Query::new();
            query.push_opt("status", status);
            query.push_opt("project_id", global.project_id);
            list_get(client, global, "/on_demand/batches", query).await
        }
        OnDemandCommand::Create(args) => {
            let mut body = serde_json::Map::new();
            body.insert("prompts".into(), json!(args.prompts));
            body.insert("models".into(), json!(args.models));
            if let Some(runs) = args.runs {
                body.insert("runs".into(), json!(runs));
            }
            if let Some(country_code) = args.country_code {
                body.insert("country_code".into(), json!(country_code));
            }
            if let Some(language_code) = args.language_code {
                body.insert("language_code".into(), json!(language_code));
            }
            if let Some(project_id) = global.project_id {
                body.insert("project_id".into(), json!(project_id));
            }
            if let Some(location_id) = args.location_id {
                body.insert("location_id".into(), json!(location_id));
            }
            if let Some(brand) = args.brand {
                body.insert("brand".into(), json!({ "name": brand }));
            }
            if !args.competitors.is_empty() {
                let comps: Vec<Value> = args
                    .competitors
                    .into_iter()
                    .map(|name| json!({ "name": name }))
                    .collect();
                body.insert("competitors".into(), Value::Array(comps));
            }
            if let Some(webhook_url) = args.webhook_url {
                body.insert("webhook_url".into(), json!(webhook_url));
            }
            if let Some(idempotency_key) = args.idempotency_key {
                body.insert("idempotency_key".into(), json!(idempotency_key));
            }
            print_response(
                client
                    .post("/on_demand/batches", Value::Object(body))
                    .await?,
                global.output,
                false,
            )
        }
        OnDemandCommand::Get { id } => print_response(
            client
                .get(&format!("/on_demand/batches/{id}"), &Vec::new())
                .await?,
            global.output,
            false,
        ),
        OnDemandCommand::Results { id, model, status } => {
            let mut query = Query::new();
            query.push_opt("model", model);
            query.push_opt("status", status);
            list_get(
                client,
                global,
                &format!("/on_demand/batches/{id}/results"),
                query,
            )
            .await
        }
    }
}

async fn run_status(client: &ApiClient, global: &GlobalArgs, range: u32) -> Result<()> {
    let mut query = project_query(client)?;
    query.push(("range".into(), range.to_string()));
    let (summary, sov, timeseries, prompts) = tokio::try_join!(
        client.get("/metrics/summary", &query),
        client.get("/metrics/sov", &query),
        client.get("/metrics/timeseries", &query),
        client.get("/metrics/prompt_summary", &query),
    )?;
    let value = json!({
        "range_days": range,
        "summary": summary.data,
        "share_of_voice": sov.data,
        "timeseries": timeseries.data,
        "prompts": prompts.data,
    });
    output::print(&value, global.output)
}

async fn run_diff(client: &ApiClient, global: &GlobalArgs, args: DiffArgs) -> Result<()> {
    let current_to = Utc::now().date_naive();
    let current_from = current_to - ChronoDuration::days(i64::from(args.range.saturating_sub(1)));
    let previous_to = current_from - ChronoDuration::days(1);
    let previous_from =
        previous_to - ChronoDuration::days(i64::from(args.compare.saturating_sub(1)));

    let mut current_query = project_query(client)?;
    current_query.push(("from".into(), current_from.to_string()));
    current_query.push(("to".into(), current_to.to_string()));
    let mut previous_query = project_query(client)?;
    previous_query.push(("from".into(), previous_from.to_string()));
    previous_query.push(("to".into(), previous_to.to_string()));

    let (current, previous) = tokio::try_join!(
        client.get("/metrics/summary", &current_query),
        client.get("/metrics/summary", &previous_query),
    )?;
    let change = numeric_difference(&current.data, &previous.data);
    let value = json!({
        "current": {
            "from": current_from,
            "to": current_to,
            "data": current.data,
        },
        "previous": {
            "from": previous_from,
            "to": previous_to,
            "data": previous.data,
        },
        "change": change,
    });
    output::print(&value, global.output)
}

fn numeric_difference(current: &Value, previous: &Value) -> Value {
    match (current, previous) {
        (Value::Number(current), Value::Number(previous)) => {
            match (current.as_f64(), previous.as_f64()) {
                (Some(current), Some(previous)) => json!(current - previous),
                _ => Value::Null,
            }
        }
        (Value::Object(current), Value::Object(previous)) => Value::Object(
            current
                .iter()
                .filter_map(|(key, value)| {
                    previous
                        .get(key)
                        .map(|other| (key.clone(), numeric_difference(value, other)))
                })
                .filter(|(_, value)| !value.is_null())
                .collect(),
        ),
        _ => Value::Null,
    }
}

async fn run_report(client: &ApiClient, global: &GlobalArgs, args: ReportArgs) -> Result<()> {
    let mut query = project_query(client)?;
    query.push(("range".into(), args.range.to_string()));
    query.push(("per_page".into(), "10".into()));
    let (summary, sov, sources, prompts) = tokio::try_join!(
        client.get("/metrics/summary", &query),
        client.get("/metrics/sov", &query),
        client.get("/metrics/top_sources", &query),
        client.get("/metrics/prompt_summary", &query),
    )?;
    let value = json!({
        "range_days": args.range,
        "summary": summary.data,
        "share_of_voice": sov.data,
        "top_sources": sources.data,
        "top_prompts": prompts.data,
    });
    if args.markdown {
        println!("# LLM Pulse report\n");
        println!("Period: last {} days\n", args.range);
        for (heading, field) in [
            ("Summary", "summary"),
            ("Share of voice", "share_of_voice"),
            ("Top sources", "top_sources"),
            ("Top prompts", "top_prompts"),
        ] {
            println!("## {heading}\n");
            println!("```json");
            println!("{}", serde_json::to_string_pretty(&value[field])?);
            println!("```\n");
        }
        Ok(())
    } else {
        output::print(&value, global.output)
    }
}

async fn run_watch(client: &ApiClient, global: &GlobalArgs, args: WatchArgs) -> Result<()> {
    loop {
        if io::stdout().is_terminal() {
            print!("\x1b[2J\x1b[H");
        }
        run_status(client, global, args.range).await?;
        eprintln!(
            "Refreshing every {} seconds. Press Ctrl+C to stop.",
            args.interval
        );
        tokio::select! {
            _ = tokio::signal::ctrl_c() => return Ok(()),
            _ = tokio::time::sleep(Duration::from_secs(args.interval)) => {}
        }
    }
}

async fn run_export(client: &ApiClient, _global: &GlobalArgs, args: ExportArgs) -> Result<()> {
    let directory = PathBuf::from(&args.directory);
    fs::create_dir_all(&directory)?;
    let mut base_query = project_query(client)?;
    base_query.push_opt("from", args.from);
    base_query.push_opt("to", args.to);
    let resources = [
        ("prompts", "/dimensions/prompts"),
        ("prompt_executions", "/dimensions/prompt_executions"),
        ("mentions", "/dimensions/mentions"),
        ("citations", "/dimensions/citations"),
        ("competitor_mentions", "/dimensions/competitor_mentions"),
        ("competitor_citations", "/dimensions/competitor_citations"),
        ("answers", "/answers"),
        ("sentiments", "/sentiments"),
    ];
    for (name, path) in resources {
        let value = fetch_all(client, path, base_query.clone()).await?;
        fs::write(
            directory.join(format!("{name}.json")),
            serde_json::to_string_pretty(&value)? + "\n",
        )?;
        fs::write(
            directory.join(format!("{name}.csv")),
            output::format_value(&value, OutputFormat::Csv)?,
        )?;
        eprintln!("Exported {name}");
    }
    println!("Export complete: {}", directory.display());
    Ok(())
}

async fn run_raw_api(client: &ApiClient, global: &GlobalArgs, args: ApiArgs) -> Result<()> {
    let path = normalize_api_path(&args.path)?;
    let query = args
        .query
        .iter()
        .map(|pair| {
            pair.split_once('=')
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
                .ok_or_else(|| CliError::Usage(format!("Invalid query '{pair}'. Use KEY=VALUE")))
        })
        .collect::<Result<Query>>()?;
    let body = args
        .body
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|error| CliError::Usage(format!("--body must be valid JSON: {error}")))?
        .unwrap_or_else(|| json!({}));
    let response = match args.method {
        HttpMethod::Get => client.get(&path, &query).await?,
        HttpMethod::Post => client.post(&path, body).await?,
        HttpMethod::Patch => client.patch(&path, body).await?,
        HttpMethod::Delete => client.delete(&path, &query).await?,
    };
    print_response(response, global.output, false)
}

fn normalize_api_path(path: &str) -> Result<String> {
    if path.contains("://")
        || path
            .chars()
            .any(|character| matches!(character, '\r' | '\n'))
    {
        return Err(CliError::Usage(
            "The API path must be relative to the configured base URL".into(),
        ));
    }
    Ok(if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    })
}

async fn run_crawl(client: &ApiClient, global: &GlobalArgs, command: CrawlCommand) -> Result<()> {
    match command {
        CrawlCommand::List { limit } => {
            let mut query = project_query(client)?;
            query.push_opt("limit", limit);
            print_response(
                client.get("/site_crawls", &query).await?,
                global.output,
                true,
            )
        }
        CrawlCommand::Run(args) => {
            let project_id = client.project_id()?;
            let mut seed_urls: Option<Vec<String>> = None;
            if let Some(file_path) = &args.urls {
                let raw = fs::read_to_string(file_path)?;
                let urls: Vec<String> = raw
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty() && !l.starts_with('#'))
                    .map(str::to_owned)
                    .collect();
                seed_urls = Some(urls);
            }
            let body = compact_object(json!({
                "project_id": project_id,
                "start_url": args.start_url,
                "mode": args.mode,
                "render_mode": args.render_mode,
                "max_rendered_urls": args.max_rendered_urls,
                "max_urls": args.max_urls,
                "max_depth": args.max_depth,
                "max_rps": args.max_rps,
                "adaptive_speed": args.adaptive_speed,
                "respect_robots_txt": args.respect_robots_txt,
                "capture_html_archive": args.capture_html_archive,
                "user_agent": args.user_agent,
                "virtual_robots_txt": args.virtual_robots_txt,
                "seed_urls": seed_urls,
            }));
            let resp = client.post("/site_crawls", body).await?;
            if !args.wait {
                return print_response(resp, global.output, false);
            }
            let run_id = resp
                .data
                .get("run")
                .and_then(|r| r.get("id"))
                .and_then(Value::as_u64)
                .map(|n| n.to_string())
                .unwrap_or_else(|| "latest".to_owned());
            loop {
                let query = project_query(client)?;
                let live = client
                    .get(&format!("/site_crawls/{run_id}/live"), &query)
                    .await?;
                let status = live
                    .data
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("crawling");
                let crawled = live
                    .data
                    .get("urls_crawled")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let rps = live
                    .data
                    .get("current_rps")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                eprintln!("[crawl #{run_id}] status={status} urls={crawled} rps={rps:.1}");
                if matches!(status, "completed" | "cancelled" | "failed") {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            let query = project_query(client)?;
            let summary = client
                .get(&format!("/site_crawls/{run_id}"), &query)
                .await?;
            if let Some(rules) = &args.fail_on_regression {
                check_crawl_regression_gate(&summary.data, rules)?;
            }
            print_response(summary, global.output, false)
        }
        CrawlCommand::Get {
            id,
            include_overview,
            logs_days,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("include_overview", include_overview);
            query.push_opt("logs_days", logs_days);
            print_response(
                client.get(&format!("/site_crawls/{id}"), &query).await?,
                global.output,
                false,
            )
        }
        CrawlCommand::Control {
            id,
            action,
            max_rps,
            finalize_partial,
        } => {
            let project_id = client.project_id()?;
            let body = compact_object(json!({
                "project_id": project_id,
                "action": action,
                "max_rps": max_rps,
                "finalize_partial": finalize_partial,
            }));
            print_response(
                client
                    .post(&format!("/site_crawls/{id}/control"), body)
                    .await?,
                global.output,
                false,
            )
        }
        CrawlCommand::Live { id } => {
            let query = project_query(client)?;
            print_response(
                client
                    .get(&format!("/site_crawls/{id}/live"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        CrawlCommand::Watch { id, interval } => {
            let secs = interval.max(1);
            loop {
                let query = project_query(client)?;
                let resp = client
                    .get(&format!("/site_crawls/{id}/live"), &query)
                    .await?;
                let done = matches!(
                    resp.data
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown"),
                    "completed" | "cancelled" | "failed"
                );
                if io::stdout().is_terminal() {
                    print!("\x1b[2J\x1b[H");
                }
                print_response(resp, global.output, false)?;
                if done {
                    return Ok(());
                }
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => return Ok(()),
                    _ = tokio::time::sleep(Duration::from_secs(secs)) => {}
                }
            }
        }
        CrawlCommand::Compare {
            id,
            base_run_id,
            sample_limit,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("base_run_id", base_run_id);
            query.push_opt("sample_limit", sample_limit);
            print_response(
                client
                    .get(&format!("/site_crawls/{id}/compare"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        CrawlCommand::Issues {
            id,
            compare_run_id,
            issue_code,
            state,
            logs_days,
            limit,
            offset,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("compare_run_id", compare_run_id);
            query.push_opt("issue_code", issue_code);
            query.push_opt("state", state);
            query.push_opt("logs_days", logs_days);
            query.push_opt("limit", limit);
            query.push_opt("offset", offset);
            print_response(
                client
                    .get(&format!("/site_crawls/{id}/issues"), &query)
                    .await?,
                global.output,
                true,
            )
        }
        CrawlCommand::Structure {
            id,
            section,
            compare_run_id,
            logs_days,
            limit,
            offset,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("section", section);
            query.push_opt("compare_run_id", compare_run_id);
            query.push_opt("logs_days", logs_days);
            query.push_opt("limit", limit);
            query.push_opt("offset", offset);
            print_response(
                client
                    .get(&format!("/site_crawls/{id}/structure"), &query)
                    .await?,
                global.output,
                true,
            )
        }
        CrawlCommand::Query(args) => {
            let project_id = client.project_id()?;
            let body = compact_object(json!({
                "project_id": project_id,
                "preset": args.preset,
                "issue_code": args.issue_code,
                "nl_query": args.nl_query,
                "search": args.search,
                "dimension_id": args.dimension_id,
                "segment": args.segment,
                "sort": args.sort,
                "direction": args.direction,
                "limit": args.limit,
                "offset": args.offset,
                "logs_days": args.logs_days,
            }));
            print_response(
                client
                    .post(&format!("/site_crawls/{}/urls/query", args.id), body)
                    .await?,
                global.output,
                true,
            )
        }
        CrawlCommand::Inspect {
            id,
            url_id,
            url,
            path,
            logs_days,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("url_id", url_id);
            query.push_opt("url", url);
            query.push_opt("path", path);
            query.push_opt("logs_days", logs_days);
            print_response(
                client
                    .get(&format!("/site_crawls/{id}/url"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        CrawlCommand::Segments {
            id,
            dimension_id,
            logs_days,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("dimension_id", dimension_id);
            query.push_opt("logs_days", logs_days);
            print_response(
                client
                    .get(&format!("/site_crawls/{id}/segments"), &query)
                    .await?,
                global.output,
                true,
            )
        }
        CrawlCommand::LogsJoin {
            id,
            logs_days,
            sample_limit,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("logs_days", logs_days);
            query.push_opt("sample_limit", sample_limit);
            print_response(
                client
                    .get(&format!("/site_crawls/{id}/logs_join"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        CrawlCommand::Inlinks {
            id,
            url_id,
            path,
            limit,
            offset,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("url_id", url_id);
            query.push_opt("path", path);
            query.push_opt("limit", limit);
            query.push_opt("offset", offset);
            print_response(
                client
                    .get(&format!("/site_crawls/{id}/inlinks"), &query)
                    .await?,
                global.output,
                true,
            )
        }
        CrawlCommand::PageContent {
            id,
            url_id,
            path,
            content_format,
            source,
            diff_mode,
            max_chars,
            compare_run_id,
        } => {
            let mut query = project_query(client)?;
            query.push_opt("url_id", url_id);
            query.push_opt("path", path);
            query.push_opt("content_format", content_format);
            query.push_opt("source", source);
            query.push_opt("diff_mode", diff_mode);
            query.push_opt("max_chars", max_chars);
            query.push_opt("compare_run_id", compare_run_id);
            print_response(
                client
                    .get(&format!("/site_crawls/{id}/page_content"), &query)
                    .await?,
                global.output,
                false,
            )
        }
        CrawlCommand::Extractions { command } => match command {
            CrawlExtractionsCommand::List => {
                let query = project_query(client)?;
                print_response(
                    client.get("/site_crawl_extractions", &query).await?,
                    global.output,
                    true,
                )
            }
            CrawlExtractionsCommand::Create {
                name,
                slug,
                extractor_type,
                expression,
                attribute_name,
                group_index,
            } => {
                let project_id = client.project_id()?;
                let body = compact_object(json!({
                    "project_id": project_id,
                    "name": name,
                    "slug": slug,
                    "extractor_type": extractor_type,
                    "expression": expression,
                    "attribute_name": attribute_name,
                    "group_index": group_index,
                }));
                print_response(
                    client.post("/site_crawl_extractions", body).await?,
                    global.output,
                    false,
                )
            }
            CrawlExtractionsCommand::Delete { id, yes } => {
                confirm_delete(&format!("site crawl extraction {id}"), yes)?;
                let query = project_query(client)?;
                print_response(
                    client
                        .delete(&format!("/site_crawl_extractions/{id}"), &query)
                        .await?,
                    global.output,
                    false,
                )
            }
            CrawlExtractionsCommand::Run { id, source } => {
                let project_id = client.project_id()?;
                let body = compact_object(json!({
                    "project_id": project_id,
                    "source": source,
                }));
                print_response(
                    client
                        .post(&format!("/site_crawls/{id}/extractions/run"), body)
                        .await?,
                    global.output,
                    false,
                )
            }
        },
        CrawlCommand::Export(args) => {
            let project_id = client.project_id()?;
            let body = compact_object(json!({
                "project_id": project_id,
                "dataset": args.dataset,
                "file_format": args.file_format,
                "preset": args.preset,
                "issue_code": args.issue_code,
                "search": args.search,
                "dimension_id": args.dimension_id,
                "segment": args.segment,
                "include_extractions": args.include_extractions,
                "inline": args.inline,
            }));
            print_response(
                client
                    .post(&format!("/site_crawls/{}/exports", args.id), body)
                    .await?,
                global.output,
                false,
            )
        }
        CrawlCommand::ExportStatus { id, export_id } => {
            let query = project_query(client)?;
            print_response(
                client
                    .get(&format!("/site_crawls/{id}/exports/{export_id}"), &query)
                    .await?,
                global.output,
                false,
            )
        }
    }
}

fn check_crawl_regression_gate(payload: &Value, rules: &str) -> Result<()> {
    let run = payload.get("run").unwrap_or(payload);
    let idx = run
        .get("urls_indexable")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let ai_ok = run
        .get("urls_ai_search_accessible")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let ai_blocked = (idx - ai_ok).max(0.0);
    let health = run
        .get("health_score")
        .and_then(Value::as_f64)
        .unwrap_or(100.0);
    let indexable_pct = run
        .get("indexable_pct")
        .and_then(Value::as_f64)
        .unwrap_or(100.0);

    for raw in rules.split(',').map(str::trim).filter(|r| !r.is_empty()) {
        if let Some((metric, thresh)) = raw.split_once('>') {
            let limit: f64 = thresh
                .trim()
                .trim_end_matches('%')
                .parse()
                .map_err(|_| CliError::Usage(format!("Invalid regression threshold: {raw}")))?;
            let actual = match metric.trim() {
                "ai_search_blocked" => ai_blocked,
                "errors_count" => run
                    .get("errors_count")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0),
                _ => continue,
            };
            if actual > limit {
                return Err(CliError::Usage(format!(
                    "Regression gate failed: {}={actual} > {limit}",
                    metric.trim()
                )));
            }
        } else if let Some((metric, thresh)) = raw.split_once('<') {
            let limit: f64 = thresh
                .trim()
                .trim_end_matches('%')
                .parse()
                .map_err(|_| CliError::Usage(format!("Invalid regression threshold: {raw}")))?;
            let actual = match metric.trim() {
                "health_score" => health,
                "indexable_pct" => indexable_pct,
                _ => continue,
            };
            if actual < limit {
                return Err(CliError::Usage(format!(
                    "Regression gate failed: {}={actual} < {limit}",
                    metric.trim()
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_api_only_accepts_relative_paths() {
        assert_eq!(
            normalize_api_path("metrics/summary").unwrap(),
            "/metrics/summary"
        );
        assert!(normalize_api_path("https://evil.example").is_err());
    }

    #[test]
    fn computes_nested_numeric_differences() {
        let current = json!({"summary": {"mentions": 10, "label": "now"}});
        let previous = json!({"summary": {"mentions": 4, "label": "before"}});
        assert_eq!(
            numeric_difference(&current, &previous),
            json!({"summary": {"mentions": 6.0}})
        );
    }
}
