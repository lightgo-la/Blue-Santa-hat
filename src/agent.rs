use crate::{
    calendar::{
        clamp_planner_date, expand_recurrence_dates, get_month_meta, holidays_for_year_month,
        is_valid_planner_date, korean_holidays_2027, HACKMAS_YEAR, TARGET_YEAR,
    },
    db,
    models::{
        AnnualGoal, GoalStatus, PlanFilter, PlanItem, Priority, Project, ProjectOverview,
        ProjectStatus, RepeatFrequency,
    },
};
use chrono::{Datelike, Duration, NaiveDate, Weekday};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::SqlitePool;
use std::{collections::HashSet, sync::OnceLock, time::Duration as StdDuration};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct AgentRequest {
    pub prompt: String,
    pub selected_date: Option<NaiveDate>,
    pub calendar_month: Option<u32>,
    pub selected_project_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentCard {
    pub kind: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub badge: Option<String>,
    pub color: Option<String>,
    pub date: Option<String>,
    pub project_id: Option<String>,
    pub progress: Option<u8>,
    pub prompt_action: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type")]
pub enum AgentUiAction {
    SwitchView {
        view: String,
    },
    FocusDate {
        year: i32,
        month: u32,
        date: String,
        project_id: Option<String>,
    },
    FocusMonth {
        year: i32,
        month: u32,
        project_id: Option<String>,
        milestone_only: Option<bool>,
    },
    FocusProject {
        project_id: String,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentResponse {
    pub reply: String,
    pub intent: String,
    pub engine: String,
    pub mutated: bool,
    pub cards: Vec<AgentCard>,
    pub actions: Vec<AgentUiAction>,
    pub suggestions: Vec<String>,
}

/* ==================== ONCE_LOCK REGEX CACHE ==================== */

macro_rules! cached_regex {
    ($fn_name:ident, $pattern:expr) => {
        fn $fn_name() -> &'static Regex {
            static RE: OnceLock<Regex> = OnceLock::new();
            RE.get_or_init(|| Regex::new($pattern).expect("invalid static regex"))
        }
    };
}

cached_regex!(
    re_en_month,
    r"(?i)\b(?P<mon>january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec)\b"
);
cached_regex!(
    re_iso_date,
    r"(?P<y>202[67])[-./](?P<m>1[0-2]|0?[1-9])[-./](?P<d>3[01]|[12][0-9]|0?[1-9])"
);
cached_regex!(
    re_invalid_iso_hint,
    r"\b202[67][-./]\d{1,2}[-./]\d{1,2}\b"
);
cached_regex!(
    re_en_date_md,
    r"(?i)\b(?P<mon>january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec)\.?\s+(?P<d>3[01]|[12][0-9]|0?[1-9])(?:st|nd|rd|th)?(?:\s*,?\s*(?P<y>202[67]))?\b"
);
cached_regex!(
    re_slash_date,
    r"(?:^|[^\d])(?P<m>1[0-2]|0?[1-9])/(?P<d>3[01]|[12][0-9]|0?[1-9])(?P<tail>[^\d]|$)"
);
cached_regex!(
    re_invalid_slash_hint,
    r"(?:^|\s)\d{1,2}/\d{1,2}(?:\s|$)"
);
cached_regex!(
    re_fraction_unit,
    r"^\s*(?:step|phase|quarter|part|times?|items?|x)\b"
);
cached_regex!(
    re_month_part,
    r"(?i)\b(?P<part>early|start\s+of|mid|middle\s+of|end\s+of|late)\s+(?P<mon>january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec)\b"
);
cached_regex!(re_quoted, r#"['"]([^'"]{2,80})['"]"#);
cached_regex!(re_code_explicit, r"(?i)code\s*[:=]?\s*([a-zA-Z0-9]{2,8})");
cached_regex!(
    re_month_range,
    r"(?i)\b(?:from\s+)?(?P<m1>january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec)\s*(?:~|-|to|through)\s*(?P<m2>january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec)\b"
);
cached_regex!(re_percent, r"(?i)(\d{1,3})\s*(%|percent)");
cached_regex!(re_shift_amount, r"(?i)(?P<num>\d{1,2})\s*(?P<unit>weeks?|days?)");
cached_regex!(re_repeat_count, r"(?i)(?P<n>\d{1,2})\s*(?:times?|x\b|weeks?|months?)");
cached_regex!(
    re_search_prefix,
    r"(?i)(?:search\s+plans?|search\s+tasks?|find\s+plans?|find\s+tasks?|search|find)\s*[:=]?\s*(.+)"
);

fn plan_strip_regexes() -> &'static Vec<Regex> {
    static RES: OnceLock<Vec<Regex>> = OnceLock::new();
    RES.get_or_init(|| {
        [
            r"(?i)\b(?:on\s+|starting\s+|from\s+)?202[67][-./]\d{1,2}[-./]\d{1,2}\b",
            r"(?i)\b(?:on\s+|starting\s+|from\s+)?(?:january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec)\.?\s+\d{1,2}(?:st|nd|rd|th)?(?:\s*,?\s*202[67])?\b",
            r"(?i)\b(?:in\s+)?(?:early|start\s+of|mid|middle\s+of|end\s+of|late)\s+(?:january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec)\b",
            r"(?i)(?:^|\s)(?:on\s+)?\d{1,2}/\d{1,2}\b",
            r"(?i)\b(?:on\s+|for\s+)?(?:next|this)\s+(?:monday|tuesday|wednesday|thursday|friday|saturday|sunday)\b",
            r"(?i)\b(?:on\s+)?(?:tomorrow|today|yesterday|selected\s+date)\b",
            r"(?i)\b(?:every\s+week|weekly|biweekly|every\s+two\s+weeks|every\s+month|monthly)\b(?:\s*\d{1,2}\s*(?:times?|weeks?|months?))?",
            r"(?i)\b\d{1,2}\s*(?:times?|x)\b",
            r"(?i)\b(?:key\s+)?milestone\b",
            r"(?i)\b(?:add|create|schedule|register|book|log|new)\s+(?:an?\s+)?(?:plan|task|event|milestone)?\b",
            r"(?i)\b(?:for|to|in|into)\s+project\b",
            r"(?i)\b(?:urgent|critical|high|low)\s*(?:priority)?\b",
            r"(?i)\b(?:as\s+done|as\s+in\s+progress|as\s+planned)\b",
        ]
        .into_iter()
        .map(|p| Regex::new(p).expect("invalid strip regex"))
        .collect()
    })
}

fn project_strip_regexes() -> &'static Vec<Regex> {
    static RES: OnceLock<Vec<Regex>> = OnceLock::new();
    RES.get_or_init(|| {
        [
            r"(?i)\(\s*code\s*[:=]?\s*[a-zA-Z0-9]{2,8}\s*\)",
            r"(?i)\bcode\s*[:=]?\s*[a-zA-Z0-9]{2,8}",
            r"(?i)\b(?:from\s+)?(?:january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec)\.?\s+\d{1,2}(?:st|nd|rd|th)?(?:\s*(?:to|through|-|~)\s*(?:january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec)\.?\s+\d{1,2}(?:st|nd|rd|th)?)?",
            r"(?i)\b(?:from\s+)?(?:january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec)\s*(?:~|-|to|through)\s*(?:january|jan|february|feb|march|mar|april|apr|may|june|jun|july|jul|august|aug|september|sept|sep|october|oct|november|nov|december|dec)\b",
            r"(?i)\b(?:create|add|new|start)\s+(?:a\s+)?project\b\s*[:=]?",
            r"(?i)\bproject\b\s*[:=]?",
            r"(?i)\b(?:in\s+)?(?:blue|purple|indigo|green|mint|emerald|gold|amber|yellow|pink|red|rose)\b",
            r"(?i)\b(?:H1|H2|Q[1-4])\b",
        ]
        .into_iter()
        .map(|p| Regex::new(p).expect("invalid project strip regex"))
        .collect()
    })
}

fn goal_strip_regexes() -> &'static Vec<Regex> {
    static RES: OnceLock<Vec<Regex>> = OnceLock::new();
    RES.get_or_init(|| {
        [
            r"(?i)\b(Q[1-4]|annual)\s*(goal)?\b",
            r"(?i)\bgoal\b",
            r"(?i)\d{1,3}\s*(%|percent)",
            r"(?i)\b(add|create|new|set|update)\b",
        ]
        .into_iter()
        .map(|p| Regex::new(p).expect("invalid goal strip regex"))
        .collect()
    })
}

pub fn detect_llm_mode() -> String {
    if std::env::var("GEMINI_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .is_some()
    {
        "hybrid-gemini".to_string()
    } else if std::env::var("OPENAI_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .is_some()
    {
        "hybrid-openai".to_string()
    } else {
        "local".to_string()
    }
}

pub async fn process_prompt(
    pool: &SqlitePool,
    req: AgentRequest,
) -> Result<AgentResponse, sqlx::Error> {
    let raw = req.prompt.trim();
    if raw.is_empty() {
        return Ok(help_response());
    }

    // Execute pipeline BEFORE persisting turn so hybrid LLM history isn't duplicated
    // and failed DB operations never leave orphan user messages.
    let response = execute_prompt_pipeline(pool, raw, &req).await?;

    let cards_json = if response.cards.is_empty() {
        None
    } else {
        serde_json::to_string(&response.cards).ok()
    };
    if let Err(err) = db::append_agent_turn(
        pool,
        raw,
        &response.reply,
        Some(&response.intent),
        cards_json.as_deref(),
    )
    .await
    {
        tracing::warn!("Failed to persist agent turn: {:?}", err);
    }

    Ok(response)
}

async fn execute_prompt_pipeline(
    pool: &SqlitePool,
    raw: &str,
    req: &AgentRequest,
) -> Result<AgentResponse, sqlx::Error> {
    let lower = raw.to_lowercase();
    let projects = db::list_projects_overview(pool).await?;
    let all_plans = db::list_plans(pool, &PlanFilter::default()).await?;
    let all_goals = db::list_goals(pool, None).await?;
    let anchor = resolve_anchor_date(req.selected_date, req.calendar_month);

    // 1. Help / Greeting
    if is_help_prompt(&lower) {
        return Ok(help_response());
    }

    // 2. Batch shift dates (e.g. "Push all March plans back 1 week", "Move BSH plans 3 days earlier")
    if is_batch_shift_prompt(&lower) {
        return handle_batch_shift_plans(pool, raw, &lower, anchor, &projects, &all_plans).await;
    }

    // 3. Keyword search across plans
    if is_search_prompt(&lower) {
        return handle_search_plans(pool, raw, &projects).await;
    }

    // 4. Create new project
    if is_create_project_prompt(&lower, raw) {
        return handle_create_project(pool, raw, &lower).await;
    }

    // 5. Goal creation or progress update
    if is_goal_mutation_prompt(&lower) {
        return handle_goal_mutation(
            pool,
            raw,
            &lower,
            &projects,
            &all_goals,
            req.selected_project_id,
        )
        .await;
    }

    // 6. Plan status update or deletion
    if is_plan_status_or_delete_prompt(&lower) {
        return handle_plan_status_or_delete(pool, raw, &lower, &all_plans, &projects).await;
    }

    // 7. Free slot / scheduling recommendation
    if is_free_slot_prompt(&lower) {
        return handle_free_slot_recommendation(raw, &lower, anchor, &all_plans);
    }

    // 8. Holiday query
    if is_holiday_query_prompt(&lower) {
        return Ok(handle_holiday_query(raw, &lower, anchor));
    }

    // 9. Create plan / task / milestone (supports weekly/biweekly/monthly recurrence)
    if is_create_plan_prompt(raw, &lower) {
        return handle_create_plan(pool, raw, &lower, anchor, &projects, req.selected_project_id)
            .await;
    }

    // 10. Project briefing / summary / upcoming milestones
    if is_briefing_or_project_query(&lower, &projects) {
        return Ok(handle_briefing_or_project_query(
            raw,
            &lower,
            &projects,
            &all_plans,
            &all_goals,
            req.selected_project_id,
        ));
    }

    // 11. Calendar / Month / Date / Roadmap navigation & query
    if is_calendar_or_navigation_prompt(raw, &lower) {
        return Ok(handle_calendar_query_or_nav(
            raw,
            &lower,
            anchor,
            &projects,
            &all_plans,
        ));
    }

    // 12. Hybrid LLM Assist Fallback (only if GEMINI_API_KEY or OPENAI_API_KEY is configured)
    if let Some(llm_reply) = try_hybrid_llm_assist(pool, raw, &projects, &all_plans, &all_goals).await
    {
        return Ok(AgentResponse {
            reply: llm_reply,
            intent: "hybrid_llm".to_string(),
            engine: detect_llm_mode(),
            mutated: false,
            cards: projects.iter().take(3).map(project_to_card).collect(),
            actions: vec![],
            suggestions: vec![
                "Add milestone Final Review for BSH on March 15".to_string(),
                "Push all March plans back 1 week".to_string(),
                "Briefing on all projects".to_string(),
            ],
        });
    }

    // 13. Deterministic local fallback
    let summary = db::get_year_summary(pool).await?;
    Ok(AgentResponse {
        reply: format!(
            "Blue Hat Agent ready! You currently have {} active projects, {} total tasks ({} completed), and {} key milestones. Try natural language commands for adding events, recurring plans, batch shifting, keyword search, or free weekday suggestions.",
            summary.active_projects, summary.total_plans, summary.done_count, summary.total_milestones
        ),
        intent: "fallback".to_string(),
        engine: "local".to_string(),
        mutated: false,
        cards: projects.iter().take(3).map(project_to_card).collect(),
        actions: vec![],
        suggestions: vec![
            "Add weekly standup 4 times for BSH starting Jan 5".to_string(),
            "Push all March plans back 1 week".to_string(),
            "Search: Demo".to_string(),
            "Briefing on all projects".to_string(),
        ],
    })
}

fn resolve_anchor_date(selected_date: Option<NaiveDate>, calendar_month: Option<u32>) -> NaiveDate {
    if let Some(d) = selected_date {
        if is_valid_planner_date(d) {
            return d;
        }
    }
    let m = calendar_month.unwrap_or(1).clamp(1, 12);
    NaiveDate::from_ymd_opt(TARGET_YEAR, m, 1).unwrap()
}

fn help_response() -> AgentResponse {
    AgentResponse {
        reply: "Hello! I'm **Blue Hat Agent**, your hack-mas 2026 & 2027 project/calendar assistant. I handle **single & recurring tasks, batch date shifts, keyword search, free weekday recommendations, and project briefings** in plain English.".to_string(),
        intent: "help".to_string(),
        engine: "local".to_string(),
        mutated: false,
        cards: vec![
            AgentCard {
                kind: "summary".into(),
                title: "Single · Recurring Tasks & Milestones".into(),
                subtitle: Some("Automatic parsing of weekly/biweekly/monthly recurrence, dates, and projects".into()),
                badge: Some("Calendar".into()),
                color: Some("#38bdf8".into()),
                date: None,
                project_id: None,
                progress: None,
                prompt_action: Some("Add weekly standup 4 times for BSH starting Jan 5".into()),
            },
            AgentCard {
                kind: "summary".into(),
                title: "Batch Date Shift & Keyword Search".into(),
                subtitle: Some("Shift a month or project's tasks transactionally, or search across plans".into()),
                badge: Some("Batch".into()),
                color: Some("#818cf8".into()),
                date: None,
                project_id: None,
                progress: None,
                prompt_action: Some("Search: Demo".into()),
            },
            AgentCard {
                kind: "summary".into(),
                title: "Free Weekday Finder & Project Briefing".into(),
                subtitle: Some("Recommend open weekdays avoiding 2027 holidays and existing tasks".into()),
                badge: Some("Assist".into()),
                color: Some("#34d399".into()),
                date: None,
                project_id: None,
                progress: None,
                prompt_action: Some("Recommend free weekdays in February".into()),
            },
        ],
        actions: vec![],
        suggestions: vec![
            "Add milestone Deploy Check for BSH on March 18".to_string(),
            "Add weekly standup 4 times for BSH starting Jan 5".to_string(),
            "Push all March plans back 1 week".to_string(),
            "Briefing on all projects".to_string(),
        ],
    }
}

fn contains_any(text: &str, keywords: &[&str]) -> bool {
    keywords.iter().any(|kw| text.contains(kw))
}

fn is_help_prompt(lower: &str) -> bool {
    contains_any(
        lower,
        &[
            "help",
            "what can you do",
            "how to use",
            "hello",
            "hi ",
            "hey",
        ],
    ) && !contains_any(
        lower,
        &[
            "add ", "create ", "show ", "recommend", "search", "push", "shift", "move", "mark ",
            "delete",
        ],
    )
}

fn is_batch_shift_prompt(lower: &str) -> bool {
    contains_any(lower, &["shift", "push", "postpone", "delay", "move"])
        && re_shift_amount().is_match(lower)
}

fn is_search_prompt(lower: &str) -> bool {
    contains_any(
        lower,
        &["search", "find:", "find plans", "find tasks"],
    ) && !contains_any(lower, &["add ", "create ", "schedule "])
}

fn is_create_project_prompt(lower: &str, raw: &str) -> bool {
    let has_proj = lower.contains("project");
    let has_create = contains_any(
        lower,
        &["new project", "create project", "add project", "create a project"],
    );
    let has_task_word = contains_any(
        lower,
        &["task", "plan", "milestone", "goal", "meeting", "standup"],
    );
    let targets_existing =
        lower.contains("for project") || lower.contains("to project") || raw.contains('[');
    if has_create && !has_task_word && !targets_existing {
        return true;
    }
    has_proj
        && contains_any(lower, &["create ", "add ", "new "])
        && !has_task_word
        && !targets_existing
}

fn is_goal_mutation_prompt(lower: &str) -> bool {
    let has_goal_ctx =
        lower.contains("goal") || contains_any(lower, &["q1", "q2", "q3", "q4"]);
    let has_goal_delete = lower.contains("goal") && contains_any(lower, &["delete", "remove"]);
    let has_action = has_goal_delete
        || contains_any(
            lower,
            &["add", "create", "update", "set", "raise", "%", "percent"],
        );
    has_goal_ctx
        && has_action
        && !contains_any(lower, &["task", "plan", "milestone"])
}

fn is_plan_status_or_delete_prompt(lower: &str) -> bool {
    let has_create = contains_any(lower, &["add ", "create ", "schedule ", "new "]);
    if has_create {
        return false;
    }
    if lower.contains("goal") && !contains_any(lower, &["plan", "task", "milestone"]) {
        return false;
    }
    contains_any(
        lower,
        &[
            "mark ",
            "complete ",
            "finish ",
            "delete ",
            "remove ",
            "cancel ",
            "set status",
        ],
    )
}

fn is_free_slot_prompt(lower: &str) -> bool {
    contains_any(
        lower,
        &[
            "free slot",
            "free weekday",
            "free day",
            "open weekday",
            "available day",
            "recommend",
        ],
    )
}

fn is_holiday_query_prompt(lower: &str) -> bool {
    let has_holiday_kw = contains_any(lower, &["holiday", "holidays"]);
    let has_create = contains_any(lower, &["add ", "create ", "schedule "]);
    has_holiday_kw && !has_create
}

fn is_create_plan_prompt(raw: &str, lower: &str) -> bool {
    if contains_any(lower, &["add ", "create ", "schedule ", "book "]) {
        return true;
    }
    if raw.trim_end().ends_with('?') {
        return false;
    }
    let has_query = contains_any(
        lower,
        &[
            "show", "list", "brief", "open", "what", "when", "check", "find", "search",
            "recommend", "summary", "overview",
        ],
    );
    !has_query
        && parse_date_from_text(raw, NaiveDate::from_ymd_opt(TARGET_YEAR, 1, 1).unwrap()).is_some()
}

fn is_briefing_or_project_query(lower: &str, projects: &[ProjectOverview]) -> bool {
    if contains_any(
        lower,
        &[
            "briefing",
            "summary",
            "overview",
            "upcoming milestone",
            "all projects",
            "project status",
        ],
    ) {
        return true;
    }
    let matches_proj = find_matching_project(lower, projects).is_some();
    matches_proj
        && extract_month(lower).is_none()
        && contains_any(lower, &["show", "open", "status", "detail"])
}

fn is_calendar_or_navigation_prompt(raw: &str, lower: &str) -> bool {
    extract_month(lower).is_some()
        || parse_date_from_text(raw, NaiveDate::from_ymd_opt(TARGET_YEAR, 1, 1).unwrap()).is_some()
        || contains_any(
            lower,
            &[
                "calendar",
                "roadmap",
                "goals",
                "milestone",
                "dec 2026",
                "december 2026",
                "hack-mas",
                "next month",
                "prev month",
                "previous month",
            ],
        )
}

/* ==================== DATE & ENTITY EXTRACTION ==================== */

fn parse_en_month_name(s: &str) -> Option<u32> {
    match s.to_ascii_lowercase().as_str() {
        "january" | "jan" => Some(1),
        "february" | "feb" => Some(2),
        "march" | "mar" => Some(3),
        "april" | "apr" => Some(4),
        "may" => Some(5),
        "june" | "jun" => Some(6),
        "july" | "jul" => Some(7),
        "august" | "aug" => Some(8),
        "september" | "sept" | "sep" => Some(9),
        "october" | "oct" => Some(10),
        "november" | "nov" => Some(11),
        "december" | "dec" => Some(12),
        _ => None,
    }
}

fn extract_month(text: &str) -> Option<u32> {
    let caps = re_en_month().captures(text)?;
    caps.name("mon").and_then(|m| parse_en_month_name(m.as_str()))
}

fn infer_planner_year(month: u32, anchor: NaiveDate) -> i32 {
    if month == 12 {
        anchor.year()
    } else {
        TARGET_YEAR
    }
}

fn parse_all_dates_from_text(text: &str, anchor: NaiveDate) -> Vec<NaiveDate> {
    let mut dates = Vec::new();

    if re_invalid_iso_hint().is_match(text) {
        for caps in re_iso_date().captures_iter(text) {
            if let (Ok(y), Ok(m), Ok(d)) = (
                caps["y"].parse::<i32>(),
                caps["m"].parse::<u32>(),
                caps["d"].parse::<u32>(),
            ) {
                if let Some(nd) = NaiveDate::from_ymd_opt(y, m, d) {
                    if is_valid_planner_date(nd) && !dates.contains(&nd) {
                        dates.push(nd);
                    }
                }
            }
        }
        return dates;
    }

    for caps in re_en_date_md().captures_iter(text) {
        if let (Some(mon), Ok(d)) = (
            caps.name("mon").and_then(|m| parse_en_month_name(m.as_str())),
            caps["d"].parse::<u32>(),
        ) {
            let y = caps
                .name("y")
                .and_then(|yr| yr.as_str().parse::<i32>().ok())
                .unwrap_or_else(|| infer_planner_year(mon, anchor));
            if let Some(nd) = NaiveDate::from_ymd_opt(y, mon, d) {
                if is_valid_planner_date(nd) && !dates.contains(&nd) {
                    dates.push(nd);
                }
            }
        }
    }

    if dates.is_empty() && re_invalid_slash_hint().is_match(text) {
        for caps in re_slash_date().captures_iter(text) {
            if let Some(day_match) = caps.name("d") {
                let after_day = &text[day_match.end()..];
                if re_fraction_unit().is_match(after_day) {
                    continue;
                }
            }
            if let (Ok(m), Ok(d)) = (caps["m"].parse::<u32>(), caps["d"].parse::<u32>()) {
                if let Some(nd) = NaiveDate::from_ymd_opt(infer_planner_year(m, anchor), m, d) {
                    if is_valid_planner_date(nd) && !dates.contains(&nd) {
                        dates.push(nd);
                    }
                }
            }
        }
        return dates;
    }

    if dates.is_empty() {
        for caps in re_slash_date().captures_iter(text) {
            if let Some(day_match) = caps.name("d") {
                let after_day = &text[day_match.end()..];
                if re_fraction_unit().is_match(after_day) {
                    continue;
                }
            }
            if let (Ok(m), Ok(d)) = (caps["m"].parse::<u32>(), caps["d"].parse::<u32>()) {
                if let Some(nd) = NaiveDate::from_ymd_opt(infer_planner_year(m, anchor), m, d) {
                    if is_valid_planner_date(nd) && !dates.contains(&nd) {
                        dates.push(nd);
                    }
                }
            }
        }
    }

    if dates.is_empty() {
        for caps in re_month_part().captures_iter(text) {
            if let Some(m) = caps.name("mon").and_then(|x| parse_en_month_name(x.as_str())) {
                let year = infer_planner_year(m, anchor);
                if let Some(meta) = get_month_meta(year, m) {
                    let part = caps["part"].to_ascii_lowercase();
                    let day = if part.starts_with("early") || part.starts_with("start") {
                        1
                    } else if part.starts_with("mid") {
                        15
                    } else {
                        meta.days_in_month
                    };
                    if let Some(nd) = NaiveDate::from_ymd_opt(year, m, day) {
                        if is_valid_planner_date(nd) {
                            dates.push(nd);
                        }
                    }
                }
            }
        }
    }

    if dates.is_empty() {
        let holiday_aliases: &[(&str, u32, u32)] = &[
            ("new year", 1, 1),
            ("lunar new year", 2, 7),
            ("independence movement", 3, 1),
            ("children's day", 5, 5),
            ("buddha's birthday", 5, 13),
            ("memorial day", 6, 6),
            ("liberation day", 8, 15),
            ("chuseok", 9, 15),
            ("national foundation", 10, 3),
            ("hangul day", 10, 9),
            ("christmas", 12, 25),
        ];
        let lower = text.to_lowercase();
        for &(kw, m, d) in holiday_aliases {
            if lower.contains(kw) {
                if let Some(nd) = NaiveDate::from_ymd_opt(TARGET_YEAR, m, d) {
                    dates.push(nd);
                    break;
                }
            }
        }
    }

    if dates.is_empty() {
        let lower = text.to_lowercase();
        if lower.contains("day after tomorrow") {
            dates.push(clamp_planner_date(anchor + Duration::days(2)));
        } else if lower.contains("tomorrow") {
            dates.push(clamp_planner_date(anchor + Duration::days(1)));
        } else if lower.contains("yesterday") {
            dates.push(clamp_planner_date(anchor - Duration::days(1)));
        } else if lower.contains("end of this month") {
            if let Some(meta) = get_month_meta(anchor.year(), anchor.month()) {
                if let Some(nd) =
                    NaiveDate::from_ymd_opt(anchor.year(), anchor.month(), meta.days_in_month)
                {
                    dates.push(nd);
                }
            }
        } else if let Some(wd_date) = parse_relative_weekday(&lower, anchor) {
            dates.push(wd_date);
        } else if lower.contains("today") || lower.contains("selected date") {
            dates.push(anchor);
        }
    }

    dates
}

pub fn parse_date_from_text(text: &str, anchor: NaiveDate) -> Option<NaiveDate> {
    parse_all_dates_from_text(text, anchor).into_iter().next()
}

fn parse_relative_weekday(lower: &str, anchor: NaiveDate) -> Option<NaiveDate> {
    let target_wd = if lower.contains("monday") {
        Some(Weekday::Mon)
    } else if lower.contains("tuesday") {
        Some(Weekday::Tue)
    } else if lower.contains("wednesday") {
        Some(Weekday::Wed)
    } else if lower.contains("thursday") {
        Some(Weekday::Thu)
    } else if lower.contains("friday") {
        Some(Weekday::Fri)
    } else if lower.contains("saturday") {
        Some(Weekday::Sat)
    } else if lower.contains("sunday") {
        Some(Weekday::Sun)
    } else {
        None
    }?;

    let is_next_week = lower.contains("next ");
    let is_this_week = lower.contains("this ");
    if !is_next_week && !is_this_week {
        return None;
    }

    let anchor_mon_offset = anchor.weekday().num_days_from_monday() as i64;
    let monday = anchor - Duration::days(anchor_mon_offset);
    let target_offset = target_wd.num_days_from_monday() as i64;
    let week_add = if is_next_week { 7 } else { 0 };
    Some(clamp_planner_date(
        monday + Duration::days(week_add + target_offset),
    ))
}

pub fn detect_recurrence(lower: &str) -> (RepeatFrequency, Option<u32>) {
    let freq = if lower.contains("biweekly") || lower.contains("every two weeks") {
        RepeatFrequency::Biweekly
    } else if lower.contains("weekly") || lower.contains("every week") {
        RepeatFrequency::Weekly
    } else if lower.contains("monthly") || lower.contains("every month") {
        RepeatFrequency::Monthly
    } else {
        RepeatFrequency::None
    };

    if freq == RepeatFrequency::None {
        return (RepeatFrequency::None, None);
    }

    let count = re_repeat_count()
        .captures(lower)
        .and_then(|c| c.name("n"))
        .and_then(|m| m.as_str().parse::<u32>().ok());
    (freq, count)
}

const PROJECT_NAME_STOPWORDS: &[&str] = &[
    "2026", "2027", "project", "system", "service", "dev", "design", "work", "study", "personal",
    "plan", "task", "goal", "milestone", "beta", "test", "winter", "summer", "spring", "fall",
    "sprint", "series",
];

fn contains_token_bounded(haystack_lower: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return false;
    }
    let is_ascii_needle = needle_lower.is_ascii();
    for (idx, _) in haystack_lower.match_indices(needle_lower) {
        let prev_ch = haystack_lower[..idx].chars().next_back();
        let next_ch = haystack_lower[idx + needle_lower.len()..].chars().next();
        if is_ascii_needle {
            let prev_conflict = prev_ch.map(|c| c.is_ascii_alphanumeric()).unwrap_or(false);
            let next_conflict = next_ch.map(|c| c.is_ascii_alphanumeric()).unwrap_or(false);
            if !prev_conflict && !next_conflict {
                return true;
            }
        } else {
            let prev_conflict = prev_ch.map(|c| c.is_alphanumeric()).unwrap_or(false);
            if !prev_conflict {
                return true;
            }
        }
    }
    false
}

fn find_matching_project<'a>(
    text_lower: &str,
    projects: &'a [ProjectOverview],
) -> Option<&'a ProjectOverview> {
    for p in projects {
        let code_low = p.project.code.to_lowercase();
        if code_low.chars().count() >= 2 && contains_token_bounded(text_lower, &code_low) {
            return Some(p);
        }
    }
    for p in projects {
        let name_low = p.project.name.to_lowercase();
        if !name_low.is_empty() && text_lower.contains(&name_low) {
            return Some(p);
        }
    }
    let has_explicit_project_word = text_lower.contains("project");
    let mut best_match: Option<(usize, &'a ProjectOverview)> = None;
    for p in projects {
        let mut matched_tokens = 0usize;
        for token in p.project.name.split_whitespace() {
            let t = token.to_lowercase();
            if t.chars().count() >= 2
                && !PROJECT_NAME_STOPWORDS.contains(&t.as_str())
                && contains_token_bounded(text_lower, &t)
            {
                matched_tokens += 1;
            }
        }
        let qualifies = matched_tokens >= 2 || (matched_tokens == 1 && has_explicit_project_word);
        if qualifies && best_match.map(|(best, _)| matched_tokens > best).unwrap_or(true) {
            best_match = Some((matched_tokens, p));
        }
    }
    best_match.map(|(_, p)| p)
}

fn detect_priority(lower: &str) -> Priority {
    if contains_any(
        lower,
        &["urgent", "critical", "high", "milestone", "deploy", "release", "launch"],
    ) {
        Priority::High
    } else if contains_any(lower, &["low", "minor", "optional"]) {
        Priority::Low
    } else {
        Priority::Medium
    }
}

fn detect_category(lower: &str) -> String {
    if contains_any(
        lower,
        &[
            "dev", "code", "api", "server", "deploy", "release", "bug", "refactor", "test",
            "standup", "sprint", "build", "hack",
        ],
    ) {
        "Dev".to_string()
    } else if contains_any(
        lower,
        &["design", "spec", "wireframe", "roadmap", "kickoff", "ui", "ux"],
    ) {
        "Design".to_string()
    } else if contains_any(
        lower,
        &["study", "learn", "read", "article", "blog", "research", "course"],
    ) {
        "Study".to_string()
    } else if contains_any(
        lower,
        &[
            "work", "meeting", "demo", "review", "retro", "sync", "pitch", "submission", "audit",
        ],
    ) {
        "Work".to_string()
    } else if contains_any(
        lower,
        &["personal", "family", "workout", "rest", "party", "holiday", "volunteer"],
    ) {
        "Personal".to_string()
    } else {
        "Dev".to_string()
    }
}

fn detect_color(lower: &str) -> String {
    if contains_any(lower, &["purple", "indigo"]) {
        "#818cf8".to_string()
    } else if contains_any(lower, &["green", "mint", "emerald"]) {
        "#34d399".to_string()
    } else if contains_any(lower, &["gold", "yellow", "amber"]) {
        "#fbbf24".to_string()
    } else if lower.contains("pink") {
        "#f472b6".to_string()
    } else if contains_any(lower, &["red", "rose"]) {
        "#fb7185".to_string()
    } else {
        "#38bdf8".to_string()
    }
}

fn extract_quoted_text(raw: &str) -> Option<String> {
    re_quoted()
        .captures(raw)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
}

pub fn clean_plan_title(raw: &str, matched_project: Option<&ProjectOverview>) -> String {
    if let Some(quoted) = extract_quoted_text(raw) {
        return quoted;
    }

    let mut s = raw.to_string();

    if let Some(p) = matched_project {
        // Case-insensitive token removal without runtime regex compile
        for token in [
            format!("[{}]", p.project.code),
            p.project.code.clone(),
            p.project.name.clone(),
        ] {
            if !token.is_empty() {
                s = remove_case_insensitive(&s, &token);
            }
        }
    }

    for re in plan_strip_regexes() {
        s = re.replace_all(&s, " ").to_string();
    }

    let mut tokens: Vec<&str> = s.split_whitespace().collect();
    let edge_words = ["on", "for", "to", "in", "at", "from", "starting", "by", "of"];
    while tokens
        .first()
        .map(|t| edge_words.contains(&t.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
    {
        tokens.remove(0);
    }
    while tokens
        .last()
        .map(|t| edge_words.contains(&t.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
    {
        tokens.pop();
    }

    let cleaned = tokens
        .join(" ")
        .trim_matches(|c: char| matches!(c, ',' | '.' | ':' | '-' | '/'))
        .trim()
        .to_string();

    if cleaned.is_empty() {
        "New Task".to_string()
    } else {
        cleaned
    }
}

/// Unicode-safe case-insensitive token removal (avoids byte-offset drift on multi-byte case folding like 'İ'
/// and respects ASCII word boundaries so codes like "RUST" never corrupt words like "Trust").
fn remove_case_insensitive(haystack: &str, needle: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    if needle.is_ascii() {
        let needle_bytes = needle.as_bytes();
        let h_bytes = haystack.as_bytes();
        if needle_bytes.len() > h_bytes.len() {
            return haystack.to_string();
        }
        let check_alnum_bounds = needle_bytes.iter().all(|b| b.is_ascii_alphanumeric());
        let mut out = String::with_capacity(haystack.len());
        let mut i = 0usize;
        while i < h_bytes.len() {
            let end = i + needle_bytes.len();
            let boundary_ok = if check_alnum_bounds {
                let prev_ok = haystack[..i]
                    .chars()
                    .next_back()
                    .map(|c| !c.is_ascii_alphanumeric())
                    .unwrap_or(true);
                let next_ok = if end <= h_bytes.len() && haystack.is_char_boundary(end) {
                    haystack[end..]
                        .chars()
                        .next()
                        .map(|c| !c.is_ascii_alphanumeric())
                        .unwrap_or(true)
                } else {
                    true
                };
                prev_ok && next_ok
            } else {
                true
            };

            if end <= h_bytes.len()
                && haystack.is_char_boundary(i)
                && haystack.is_char_boundary(end)
                && boundary_ok
                && h_bytes[i..end].eq_ignore_ascii_case(needle_bytes)
            {
                out.push(' ');
                i = end;
            } else {
                let ch = haystack[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
        }
        out
    } else {
        haystack.replace(needle, " ")
    }
}

/* ==================== INTENT HANDLERS ==================== */

async fn handle_batch_shift_plans(
    pool: &SqlitePool,
    _raw: &str,
    lower: &str,
    anchor: NaiveDate,
    projects: &[ProjectOverview],
    all_plans: &[PlanItem],
) -> Result<AgentResponse, sqlx::Error> {
    let Some(caps) = re_shift_amount().captures(lower) else {
        return Ok(help_response());
    };
    let num: i64 = caps["num"].parse().unwrap_or(0);
    if num <= 0 {
        return Ok(AgentResponse {
            reply: "Shift amount must be at least 1 day or 1 week (e.g., `Push all March plans back 1 week`).".into(),
            intent: "batch_shift_invalid".into(),
            engine: "local".into(),
            mutated: false,
            cards: vec![],
            actions: vec![],
            suggestions: vec![
                "Push all March plans back 1 week".into(),
                "Move all January plans 3 days earlier".into(),
            ],
        });
    }
    let unit = &caps["unit"];
    let raw_days = (if unit.to_ascii_lowercase().starts_with("week") {
        num * 7
    } else {
        num
    })
    .min(365);
    let is_earlier = contains_any(lower, &["earlier", "forward"]);
    let delta_days = if is_earlier { -raw_days } else { raw_days };

    let target_month = extract_month(lower);
    let target_project = find_matching_project(lower, projects);
    let include_done = lower.contains("include done");

    let matching_ids: Vec<Uuid> = all_plans
        .iter()
        .filter(|p| {
            let month_ok = match target_month {
                Some(m) => p.date.month() == m,
                None => target_project.is_some() || p.date.month() == anchor.month(),
            };
            let proj_ok = match target_project {
                Some(tp) => p.project_id == Some(tp.project.id),
                None => true,
            };
            let status_ok = include_done || p.status != GoalStatus::Done;
            month_ok && proj_ok && status_ok
        })
        .map(|p| p.id)
        .collect();

    if matching_ids.is_empty() {
        return Ok(AgentResponse {
            reply: "No matching pending plans found to shift. Try specifying a month or project code (e.g., `Push all March plans back 1 week`).".into(),
            intent: "batch_shift_empty".into(),
            engine: "local".into(),
            mutated: false,
            cards: vec![],
            actions: vec![],
            suggestions: vec![
                "Push all January plans back 3 days".into(),
                "Briefing on all projects".into(),
            ],
        });
    }

    let outcome = db::shift_plans_dates(pool, &matching_ids, delta_days).await?;
    if outcome.actually_moved == 0 {
        return Ok(AgentResponse {
            reply: "Target plans are already at the planner boundary (2026-12-01 ~ 2027-12-31) and cannot be shifted further.".into(),
            intent: "batch_shift_boundary".into(),
            engine: "local".into(),
            mutated: false,
            cards: outcome
                .updated
                .iter()
                .take(5)
                .map(|p| plan_to_card(p, projects))
                .collect(),
            actions: vec![],
            suggestions: vec!["Briefing on all projects".into()],
        });
    }

    let shifted = outcome.updated;
    let focus_year = shifted.first().map(|p| p.date.year()).unwrap_or(anchor.year());
    let focus_month = shifted
        .first()
        .map(|p| p.date.month())
        .or(target_month)
        .unwrap_or(anchor.month());

    let dir_label = if delta_days > 0 {
        format!("pushed back by {} day(s)", delta_days)
    } else {
        format!("moved earlier by {} day(s)", -delta_days)
    };
    let clamp_note = if outcome.clamped_at_boundary > 0 {
        format!(" ({} clamped at boundary)", outcome.clamped_at_boundary)
    } else {
        String::new()
    };

    Ok(AgentResponse {
        reply: format!(
            "Shifted **{} task(s)** ({}) in a single transaction!{}",
            outcome.actually_moved, dir_label, clamp_note
        ),
        intent: "batch_shift_plans".into(),
        engine: "local".into(),
        mutated: true,
        cards: shifted
            .iter()
            .take(5)
            .map(|p| plan_to_card(p, projects))
            .collect(),
        actions: vec![
            AgentUiAction::SwitchView {
                view: "calendar".into(),
            },
            AgentUiAction::FocusMonth {
                year: focus_year,
                month: focus_month,
                project_id: target_project.map(|p| p.project.id.to_string()),
                milestone_only: Some(false),
            },
        ],
        suggestions: vec![
            format!("Show {} schedule", month_name(focus_month)),
            "Open 2027 roadmap".into(),
        ],
    })
}

async fn handle_search_plans(
    pool: &SqlitePool,
    raw: &str,
    projects: &[ProjectOverview],
) -> Result<AgentResponse, sqlx::Error> {
    let keyword = extract_quoted_text(raw)
        .or_else(|| {
            re_search_prefix()
                .captures(raw)
                .and_then(|c| c.get(1))
                .map(|m| m.as_str().trim().to_string())
        })
        .unwrap_or_else(|| raw.trim().to_string());

    let keyword = keyword.trim().to_string();

    if keyword.is_empty() {
        return Ok(AgentResponse {
            reply: "Please include a keyword to search (e.g., `Search: Demo`).".into(),
            intent: "search_plans".into(),
            engine: "local".into(),
            mutated: false,
            cards: vec![],
            actions: vec![],
            suggestions: vec!["Search: Demo".into(), "Search: hack-mas".into()],
        });
    }

    let results = db::list_plans(
        pool,
        &PlanFilter {
            search: Some(&keyword),
            ..Default::default()
        },
    )
    .await?;

    let actions = results
        .first()
        .map(|first| {
            vec![
                AgentUiAction::SwitchView {
                    view: "calendar".into(),
                },
                AgentUiAction::FocusDate {
                    year: first.date.year(),
                    month: first.date.month(),
                    date: first.date.format("%Y-%m-%d").to_string(),
                    project_id: None,
                },
            ]
        })
        .unwrap_or_default();

    Ok(AgentResponse {
        reply: if results.is_empty() {
            format!("No matching plans found for **\"{}\"**.", keyword)
        } else {
            format!(
                "Found **{} result(s)** for **\"{}\"** — click any card to jump to its date!",
                results.len(),
                keyword
            )
        },
        intent: "search_plans".into(),
        engine: "local".into(),
        mutated: false,
        cards: results
            .iter()
            .take(6)
            .map(|p| plan_to_card(p, projects))
            .collect(),
        actions,
        suggestions: vec![
            "Show upcoming milestones".into(),
            "Briefing on all projects".into(),
        ],
    })
}

async fn handle_create_plan(
    pool: &SqlitePool,
    raw: &str,
    lower: &str,
    anchor: NaiveDate,
    projects: &[ProjectOverview],
    selected_project_id: Option<Uuid>,
) -> Result<AgentResponse, sqlx::Error> {
    let start_date = parse_date_from_text(raw, anchor).unwrap_or(anchor);
    let (repeat_freq, repeat_count) = detect_recurrence(lower);
    let dates = expand_recurrence_dates(start_date, &repeat_freq, repeat_count);

    let matched_project = find_matching_project(lower, projects);
    let explicit_general = contains_any(lower, &["general task", "no project", "personal only"]);
    let project_ref = if explicit_general {
        None
    } else if let Some(p) = matched_project {
        Some(p)
    } else if contains_any(lower, &["current project", "this project"]) {
        selected_project_id.and_then(|sid| projects.iter().find(|p| p.project.id == sid))
    } else {
        None
    };

    let is_milestone = contains_any(
        lower,
        &["milestone", "★", "launch", "release", "kickoff", "submission"],
    );
    let priority = detect_priority(lower);
    let category = detect_category(lower);
    let status = if lower.contains("as done") {
        GoalStatus::Done
    } else if lower.contains("in progress") {
        GoalStatus::InProgress
    } else {
        GoalStatus::Planned
    };

    let title = clean_plan_title(raw, project_ref);

    let items: Vec<PlanItem> = dates
        .iter()
        .enumerate()
        .map(|(idx, &d)| PlanItem {
            id: Uuid::new_v4(),
            date: d,
            title: if dates.len() > 1 {
                format!("{} ({}/{})", title, idx + 1, dates.len())
            } else {
                title.clone()
            },
            category: category.clone(),
            status: status.clone(),
            priority: priority.clone(),
            is_milestone,
            project_id: project_ref.map(|p| p.project.id),
            note: Some(format!("Created via Blue Hat Agent (\"{}\")", raw)),
        })
        .collect();

    if items.len() == 1 {
        db::create_plan(pool, &items[0]).await?;
    } else {
        db::create_plans_batch(pool, &items).await?;
    }

    let proj_label = project_ref
        .map(|p| format!("[{}] {}", p.project.code, p.project.name))
        .unwrap_or_else(|| "General".to_string());
    let ms_tag = if is_milestone { " ★ Milestone" } else { "" };

    let reply = if items.len() > 1 {
        format!(
            "Scheduled **{}** recurring tasks (**{}**) starting {} and jumped to the calendar! (Project: {})",
            items.len(),
            title,
            start_date.format("%Y-%m-%d"),
            proj_label
        )
    } else {
        format!(
            "Added **{}**{} on {} and focused the calendar! (Project: {} · Category: {})",
            title,
            ms_tag,
            start_date.format("%Y-%m-%d"),
            proj_label,
            category
        )
    };

    Ok(AgentResponse {
        reply,
        intent: if items.len() > 1 {
            "create_recurring_plans"
        } else {
            "create_plan"
        }
        .to_string(),
        engine: "local".to_string(),
        mutated: true,
        cards: items
            .iter()
            .take(4)
            .map(|it| plan_to_card(it, projects))
            .collect(),
        actions: vec![
            AgentUiAction::SwitchView {
                view: "calendar".to_string(),
            },
            AgentUiAction::FocusDate {
                year: start_date.year(),
                month: start_date.month(),
                date: start_date.format("%Y-%m-%d").to_string(),
                project_id: None,
            },
        ],
        suggestions: vec![
            format!("Show {} schedule", month_name(start_date.month())),
            format!("Mark {} as done", title),
            format!("Recommend free weekdays in {}", month_name(start_date.month())),
        ],
    })
}

async fn handle_create_project(
    pool: &SqlitePool,
    raw: &str,
    lower: &str,
) -> Result<AgentResponse, sqlx::Error> {
    let color = detect_color(lower);
    let status = if lower.contains("planning") {
        ProjectStatus::Planning
    } else if lower.contains("onhold") || lower.contains("on hold") {
        ProjectStatus::OnHold
    } else {
        ProjectStatus::Active
    };

    let explicit_code = re_code_explicit()
        .captures(raw)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_uppercase());

    let anchor = NaiveDate::from_ymd_opt(TARGET_YEAR, 1, 1).unwrap();
    let parsed_dates = parse_all_dates_from_text(raw, anchor);
    let (start_date, target_date) = if parsed_dates.len() >= 2 {
        let mut sorted = parsed_dates;
        sorted.sort();
        (Some(sorted[0]), Some(*sorted.last().unwrap()))
    } else if let Some((s, t)) = parse_month_range(raw) {
        (Some(s), Some(t))
    } else if let Some(q) = extract_quarter(lower) {
        quarter_date_range(q)
    } else if lower.contains("h1") || lower.contains("first half") {
        (
            NaiveDate::from_ymd_opt(TARGET_YEAR, 1, 1),
            NaiveDate::from_ymd_opt(TARGET_YEAR, 6, 30),
        )
    } else if lower.contains("h2") || lower.contains("second half") {
        (
            NaiveDate::from_ymd_opt(TARGET_YEAR, 7, 1),
            NaiveDate::from_ymd_opt(TARGET_YEAR, 12, 31),
        )
    } else if parsed_dates.len() == 1 {
        let d = parsed_dates[0];
        let end = clamp_planner_date(d + Duration::days(60));
        (Some(d), Some(end))
    } else {
        (
            NaiveDate::from_ymd_opt(TARGET_YEAR, 1, 1),
            NaiveDate::from_ymd_opt(TARGET_YEAR, 6, 30),
        )
    };

    let name = if let Some(q) = extract_quoted_text(raw) {
        q
    } else {
        let mut s = raw.to_string();
        for re in project_strip_regexes() {
            s = re.replace_all(&s, " ").to_string();
        }
        let cleaned = s.split_whitespace().collect::<Vec<_>>().join(" ");
        if cleaned.is_empty() {
            "New 2027 Project".to_string()
        } else {
            cleaned
        }
    };

    let code = explicit_code.unwrap_or_else(|| {
        let ascii: String = name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(4)
            .collect::<String>()
            .to_uppercase();
        if ascii.len() >= 2 {
            ascii
        } else {
            "PROJ".to_string()
        }
    });

    let project = Project {
        id: Uuid::new_v4(),
        name: name.clone(),
        code: code.clone(),
        color: color.clone(),
        status,
        start_date,
        target_date,
        description: Some(format!("Created via Blue Hat Agent (\"{}\")", raw)),
    };

    db::create_project(pool, &project).await?;
    let overview = db::build_project_overview(pool, project).await?;

    Ok(AgentResponse {
        reply: format!(
            "Created new project **[{}] {}** ({} ~ {}) and selected it in the Project Hub!",
            code,
            name,
            start_date
                .map(|d| d.to_string())
                .unwrap_or_else(|| "TBD".into()),
            target_date
                .map(|d| d.to_string())
                .unwrap_or_else(|| "TBD".into()),
        ),
        intent: "create_project".to_string(),
        engine: "local".to_string(),
        mutated: true,
        cards: vec![project_to_card(&overview)],
        actions: vec![
            AgentUiAction::SwitchView {
                view: "projects".to_string(),
            },
            AgentUiAction::FocusProject {
                project_id: overview.project.id.to_string(),
            },
        ],
        suggestions: vec![
            format!(
                "Add kickoff milestone for {} on {}",
                code,
                start_date
                    .map(|d| format!("{} {}", month_name(d.month()), d.day()))
                    .unwrap_or_else(|| "May 1".into()),
            ),
            "Open 2027 roadmap".to_string(),
            "Briefing on all projects".to_string(),
        ],
    })
}

pub fn parse_month_range(raw: &str) -> Option<(NaiveDate, NaiveDate)> {
    let caps = re_month_range().captures(raw)?;
    let m1 = parse_en_month_name(&caps["m1"])?;
    let m2 = parse_en_month_name(&caps["m2"])?;
    let (sm, em) = if m1 <= m2 { (m1, m2) } else { (m2, m1) };
    let start = NaiveDate::from_ymd_opt(TARGET_YEAR, sm, 1)?;
    let end_meta = get_month_meta(TARGET_YEAR, em)?;
    let end = NaiveDate::from_ymd_opt(TARGET_YEAR, em, end_meta.days_in_month)?;
    Some((start, end))
}

fn extract_quarter(lower: &str) -> Option<u8> {
    if lower.contains("q1") {
        Some(1)
    } else if lower.contains("q2") {
        Some(2)
    } else if lower.contains("q3") {
        Some(3)
    } else if lower.contains("q4") {
        Some(4)
    } else if lower.contains("annual") {
        Some(0)
    } else {
        None
    }
}

fn quarter_date_range(q: u8) -> (Option<NaiveDate>, Option<NaiveDate>) {
    match q {
        1 => (
            NaiveDate::from_ymd_opt(TARGET_YEAR, 1, 1),
            NaiveDate::from_ymd_opt(TARGET_YEAR, 3, 31),
        ),
        2 => (
            NaiveDate::from_ymd_opt(TARGET_YEAR, 4, 1),
            NaiveDate::from_ymd_opt(TARGET_YEAR, 6, 30),
        ),
        3 => (
            NaiveDate::from_ymd_opt(TARGET_YEAR, 7, 1),
            NaiveDate::from_ymd_opt(TARGET_YEAR, 9, 30),
        ),
        4 => (
            NaiveDate::from_ymd_opt(TARGET_YEAR, 10, 1),
            NaiveDate::from_ymd_opt(TARGET_YEAR, 12, 31),
        ),
        _ => (
            NaiveDate::from_ymd_opt(TARGET_YEAR, 1, 1),
            NaiveDate::from_ymd_opt(TARGET_YEAR, 12, 31),
        ),
    }
}

const GOAL_MATCH_STOPWORDS: &[&str] = &[
    "goal", "progress", "update", "set", "raise", "delete", "remove", "quarter", "annual", "to",
    "for",
];

fn find_best_matching_goal<'a>(
    lower: &str,
    quarter: Option<u8>,
    matched_project: Option<&ProjectOverview>,
    goals: &'a [AnnualGoal],
) -> Option<&'a AnnualGoal> {
    let mut best: Option<(usize, &'a AnnualGoal)> = None;
    for g in goals {
        if let Some(q) = quarter {
            if g.quarter != q {
                continue;
            }
        }
        let mut score = 0usize;
        if quarter.is_some() {
            score += 10;
        }
        if let Some(p) = matched_project {
            if g.project_id == Some(p.project.id) {
                score += 50;
            }
        }
        for tok in g.title.split_whitespace() {
            let t = tok.to_lowercase();
            if t.chars().count() >= 2
                && !GOAL_MATCH_STOPWORDS.contains(&t.as_str())
                && lower.contains(&t)
            {
                score += t.chars().count() * 5;
            }
        }
        if score > 0 && best.map(|(bs, _)| score > bs).unwrap_or(true) {
            best = Some((score, g));
        }
    }
    best.map(|(_, g)| g)
}

async fn handle_goal_mutation(
    pool: &SqlitePool,
    raw: &str,
    lower: &str,
    projects: &[ProjectOverview],
    goals: &[AnnualGoal],
    selected_project_id: Option<Uuid>,
) -> Result<AgentResponse, sqlx::Error> {
    let pct = re_percent()
        .captures(raw)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<u8>().ok())
        .map(|v| v.min(100));

    let is_create = contains_any(lower, &["add ", "create ", "new "]);
    let is_delete = !is_create && contains_any(lower, &["delete", "remove"]);
    let quarter = extract_quarter(lower);
    let matched_project = find_matching_project(lower, projects);

    if is_delete {
        if let Some(goal) = find_best_matching_goal(lower, quarter, matched_project, goals) {
            db::delete_goal(pool, goal.id).await?;
            return Ok(AgentResponse {
                reply: format!(
                    "Deleted {} goal **{}**.",
                    quarter_label(goal.quarter),
                    goal.title
                ),
                intent: "delete_goal".to_string(),
                engine: "local".to_string(),
                mutated: true,
                cards: vec![],
                actions: vec![AgentUiAction::SwitchView {
                    view: "roadmap".into(),
                }],
                suggestions: vec!["Open 2027 roadmap".into()],
            });
        }
        return Ok(AgentResponse {
            reply: "Could not find a matching goal to delete. Try including a quarter (e.g., `Q1`) or keywords from the goal title.".into(),
            intent: "goal_not_found".into(),
            engine: "local".into(),
            mutated: false,
            cards: vec![],
            actions: vec![],
            suggestions: vec!["Open 2027 roadmap".into()],
        });
    }

    if !is_create {
        let Some(new_progress) = pct else {
            return Ok(AgentResponse {
                reply: "Please specify a percentage (%) to update goal progress (e.g., `Set Q1 goal progress to 80%`).".into(),
                intent: "goal_update_help".to_string(),
                engine: "local".to_string(),
                mutated: false,
                cards: vec![],
                actions: vec![AgentUiAction::SwitchView {
                    view: "roadmap".into(),
                }],
                suggestions: vec![
                    "Set Q1 goal progress to 80%".into(),
                    "Add Q2 goal: Ship Core Architecture".into(),
                ],
            });
        };

        if let Some(mut goal) =
            find_best_matching_goal(lower, quarter, matched_project, goals).cloned()
        {
            goal.progress = new_progress;
            db::update_goal(pool, &goal).await?;
            return Ok(AgentResponse {
                reply: format!(
                    "Updated **{}** progress to **{}%**!",
                    goal.title, new_progress
                ),
                intent: "update_goal".to_string(),
                engine: "local".to_string(),
                mutated: true,
                cards: vec![AgentCard {
                    kind: "goal".into(),
                    title: goal.title,
                    subtitle: Some(format!("Progress updated to {}%", new_progress)),
                    badge: Some(quarter_label(goal.quarter).into()),
                    color: Some("#38bdf8".into()),
                    date: None,
                    project_id: goal.project_id.map(|u| u.to_string()),
                    progress: Some(new_progress),
                    prompt_action: None,
                }],
                actions: vec![AgentUiAction::SwitchView {
                    view: "roadmap".into(),
                }],
                suggestions: vec![
                    "Briefing on all projects".into(),
                    "Open 2027 roadmap".into(),
                ],
            });
        }

        return Ok(AgentResponse {
            reply: "Could not find a matching goal to update. Please check the quarter (`Q1`–`Q4`) or title keywords.".into(),
            intent: "goal_not_found".into(),
            engine: "local".into(),
            mutated: false,
            cards: vec![],
            actions: vec![],
            suggestions: vec!["Open 2027 roadmap".into()],
        });
    }

    let q = quarter.unwrap_or(1);
    let title = extract_quoted_text(raw).unwrap_or_else(|| {
        let mut s = raw.to_string();
        for re in goal_strip_regexes() {
            s = re.replace_all(&s, " ").to_string();
        }
        let cleaned = s.split_whitespace().collect::<Vec<_>>().join(" ");
        if cleaned.is_empty() {
            "New Quarterly Goal".to_string()
        } else {
            cleaned
        }
    });

    let project_id = matched_project.map(|p| p.project.id).or_else(|| {
        if lower.contains("current project") {
            selected_project_id
        } else {
            None
        }
    });

    let goal = AnnualGoal {
        id: Uuid::new_v4(),
        quarter: q,
        title: title.clone(),
        progress: pct.unwrap_or(0),
        project_id,
        note: Some("Created via Blue Hat Agent".to_string()),
    };
    db::create_goal(pool, &goal).await?;

    Ok(AgentResponse {
        reply: format!(
            "Added {} goal **{}** ({}%) and opened the Roadmap & Goals view!",
            quarter_label(q),
            title,
            goal.progress
        ),
        intent: "create_goal".to_string(),
        engine: "local".to_string(),
        mutated: true,
        cards: vec![AgentCard {
            kind: "goal".into(),
            title,
            subtitle: Some(format!("Initial progress {}%", goal.progress)),
            badge: Some(quarter_label(q).into()),
            color: Some("#38bdf8".into()),
            date: None,
            project_id: project_id.map(|u| u.to_string()),
            progress: Some(goal.progress),
            prompt_action: None,
        }],
        actions: vec![AgentUiAction::SwitchView {
            view: "roadmap".into(),
        }],
        suggestions: vec![
            format!("Set {} goal progress to 50%", quarter_label(q)),
            "Briefing on all projects".into(),
        ],
    })
}

const PLAN_MATCH_STOPWORDS: &[&str] = &[
    "mark", "complete", "done", "delete", "remove", "cancel", "task", "plan", "status", "as",
    "to", "set", "in", "progress", "planned", "finish",
];

async fn handle_plan_status_or_delete(
    pool: &SqlitePool,
    raw: &str,
    lower: &str,
    plans: &[PlanItem],
    projects: &[ProjectOverview],
) -> Result<AgentResponse, sqlx::Error> {
    let is_delete = contains_any(lower, &["delete", "remove", "cancel"]);
    let target_status = if lower.contains("in progress") {
        GoalStatus::InProgress
    } else if lower.contains("planned") {
        GoalStatus::Planned
    } else {
        GoalStatus::Done
    };

    let mut best: Option<(usize, &PlanItem)> = None;
    for plan in plans {
        let p_low = plan.title.to_lowercase();
        let mut score = 0usize;
        if !p_low.is_empty() && lower.contains(&p_low) {
            score += 100;
        }
        for tok in p_low.split_whitespace() {
            if tok.chars().count() >= 2
                && !PLAN_MATCH_STOPWORDS.contains(&tok)
                && lower.contains(tok)
            {
                score += tok.chars().count();
            }
        }
        if score > 0 && best.map(|(bs, _)| score > bs).unwrap_or(true) {
            best = Some((score, plan));
        }
    }

    let Some((_, matched)) = best else {
        return Ok(AgentResponse {
            reply: format!(
                "Could not find a task matching \"{}\". Try including key words from the task title (e.g., `Mark MVP Internal Demo as done`).",
                raw
            ),
            intent: "plan_not_found".into(),
            engine: "local".into(),
            mutated: false,
            cards: plans
                .iter()
                .filter(|p| p.status != GoalStatus::Done)
                .take(3)
                .map(|p| plan_to_card(p, projects))
                .collect(),
            actions: vec![],
            suggestions: plans
                .iter()
                .filter(|p| p.status != GoalStatus::Done)
                .take(3)
                .map(|p| format!("Mark {} as done", p.title))
                .collect(),
        });
    };

    let mut updated = matched.clone();
    if is_delete {
        db::delete_plan(pool, updated.id).await?;
        return Ok(AgentResponse {
            reply: format!("Deleted **{}** ({}).", updated.title, updated.date),
            intent: "delete_plan".into(),
            engine: "local".into(),
            mutated: true,
            cards: vec![],
            actions: vec![AgentUiAction::FocusMonth {
                year: updated.date.year(),
                month: updated.date.month(),
                project_id: None,
                milestone_only: None,
            }],
            suggestions: vec![format!("Show {} schedule", month_name(updated.date.month()))],
        });
    }

    updated.status = target_status.clone();
    db::update_plan(pool, &updated).await?;

    let status_en = match target_status {
        GoalStatus::Planned => "Planned",
        GoalStatus::InProgress => "In Progress",
        GoalStatus::Done => "Done",
    };

    let actions = if let Some(pid) = updated.project_id {
        vec![
            AgentUiAction::SwitchView {
                view: "projects".into(),
            },
            AgentUiAction::FocusProject {
                project_id: pid.to_string(),
            },
        ]
    } else {
        vec![AgentUiAction::FocusDate {
            year: updated.date.year(),
            month: updated.date.month(),
            date: updated.date.format("%Y-%m-%d").to_string(),
            project_id: None,
        }]
    };

    Ok(AgentResponse {
        reply: format!(
            "Updated **{}** ({}) to **{}**! Linked project progress has been recalculated.",
            updated.title, updated.date, status_en
        ),
        intent: "update_plan_status".into(),
        engine: "local".into(),
        mutated: true,
        cards: vec![plan_to_card(&updated, projects)],
        actions,
        suggestions: vec![
            "Briefing on all projects".into(),
            format!("Show {} schedule", month_name(updated.date.month())),
        ],
    })
}

fn handle_free_slot_recommendation(
    _raw: &str,
    lower: &str,
    anchor: NaiveDate,
    all_plans: &[PlanItem],
) -> Result<AgentResponse, sqlx::Error> {
    let target_year = if lower.contains("2026") {
        HACKMAS_YEAR
    } else if extract_month(lower).is_some() {
        TARGET_YEAR
    } else {
        anchor.year()
    };
    let month = extract_month(lower)
        .or_else(|| {
            if lower.contains("next month") {
                Some(if anchor.month() == 12 {
                    1
                } else {
                    anchor.month() + 1
                })
            } else {
                Some(anchor.month())
            }
        })
        .unwrap_or(1);

    let meta = get_month_meta(target_year, month).unwrap();
    let holidays: HashSet<NaiveDate> = holidays_for_year_month(target_year, month)
        .into_iter()
        .map(|h| h.date)
        .collect();
    let busy_dates: HashSet<NaiveDate> = all_plans
        .iter()
        .filter(|p| p.date.year() == target_year && p.date.month() == month)
        .map(|p| p.date)
        .collect();

    let mut free_weekdays = Vec::new();
    for day in 1..=meta.days_in_month {
        let d = NaiveDate::from_ymd_opt(target_year, month, day).unwrap();
        let is_weekend = matches!(d.weekday(), Weekday::Sat | Weekday::Sun);
        if !is_weekend && !holidays.contains(&d) && !busy_dates.contains(&d) {
            free_weekdays.push(d);
        }
    }

    let mut picked = Vec::new();
    if free_weekdays.len() <= 4 {
        picked = free_weekdays.clone();
    } else {
        for i in 0..4 {
            let idx = (i * (free_weekdays.len() - 1)) / 3;
            picked.push(free_weekdays[idx]);
        }
    }

    let cards: Vec<AgentCard> = picked
        .iter()
        .map(|d| {
            let date_str = d.format("%Y-%m-%d").to_string();
            AgentCard {
                kind: "free_slot".into(),
                title: format!(
                    "{} {} ({})",
                    month_name(d.month()),
                    d.day(),
                    weekday_en(d.weekday())
                ),
                subtitle: Some("Open weekday — no holidays, weekends, or existing tasks".into()),
                badge: Some("Open Slot".into()),
                color: Some("#34d399".into()),
                date: Some(date_str.clone()),
                project_id: None,
                progress: None,
                prompt_action: Some(format!("Add focus sprint for BSH on {}", date_str)),
            }
        })
        .collect();

    let suggestions = picked
        .iter()
        .take(2)
        .map(|d| format!("Add milestone on {}", d.format("%Y-%m-%d")))
        .chain(std::iter::once(format!("Show {} holidays", month_name(month))))
        .collect();

    Ok(AgentResponse {
        reply: format!(
            "Found **{} open weekdays** in {} {} (excluding weekends, holidays, and existing tasks). Here are {} balanced recommendations — click a card to schedule immediately!",
            free_weekdays.len(),
            month_name(month),
            target_year,
            picked.len()
        ),
        intent: "free_slots".into(),
        engine: "local".into(),
        mutated: false,
        cards,
        actions: vec![
            AgentUiAction::SwitchView {
                view: "calendar".into(),
            },
            AgentUiAction::FocusMonth {
                year: target_year,
                month,
                project_id: None,
                milestone_only: Some(false),
            },
        ],
        suggestions,
    })
}

fn handle_holiday_query(_raw: &str, lower: &str, anchor: NaiveDate) -> AgentResponse {
    let all_year = contains_any(lower, &["all holidays", "2027 holidays", "full year"]);
    let month = if all_year { None } else { extract_month(lower) };
    let target_year = if lower.contains("2026") {
        HACKMAS_YEAR
    } else if month.is_some() || all_year {
        TARGET_YEAR
    } else {
        anchor.year()
    };

    let holidays = match month {
        Some(m) => holidays_for_year_month(target_year, m),
        None if all_year => korean_holidays_2027(),
        None => {
            let m_holidays = holidays_for_year_month(target_year, anchor.month());
            if m_holidays.is_empty() {
                korean_holidays_2027()
            } else {
                m_holidays
            }
        }
    };

    let focus_year = holidays.first().map(|h| h.date.year()).unwrap_or(target_year);
    let target_month = month.unwrap_or_else(|| {
        holidays
            .first()
            .map(|h| h.date.month())
            .unwrap_or(anchor.month())
    });

    let cards: Vec<AgentCard> = holidays
        .iter()
        .take(8)
        .map(|h| AgentCard {
            kind: "holiday".into(),
            title: format!("{} · {}", h.date.format("%m/%d"), h.name),
            subtitle: Some(format!(
                "{} ({}){}",
                h.date.format("%Y-%m-%d"),
                weekday_en(h.date.weekday()),
                if h.is_substitute {
                    " · Substitute Holiday"
                } else {
                    ""
                }
            )),
            badge: Some("Holiday".into()),
            color: Some("#fb7185".into()),
            date: Some(h.date.format("%Y-%m-%d").to_string()),
            project_id: None,
            progress: None,
            prompt_action: None,
        })
        .collect();

    let reply = if let Some(m) = month {
        if holidays.is_empty() {
            format!(
                "There are no public holidays in {} {} — great month for focused project sprints!",
                month_name(m),
                target_year
            )
        } else {
            format!(
                "There are **{} holiday(s)** in {} {}. Focused the calendar on {}!",
                holidays.len(),
                month_name(m),
                target_year,
                month_name(m)
            )
        }
    } else {
        format!(
            "There are **{} public holidays** in 2027 (including substitute holidays), anchored around Lunar New Year (Feb 6–9) and Chuseok (Sep 14–16).",
            korean_holidays_2027().len()
        )
    };

    AgentResponse {
        reply,
        intent: "holidays".into(),
        engine: "local".into(),
        mutated: false,
        cards,
        actions: vec![
            AgentUiAction::SwitchView {
                view: "calendar".into(),
            },
            AgentUiAction::FocusMonth {
                year: focus_year,
                month: target_month,
                project_id: None,
                milestone_only: Some(false),
            },
        ],
        suggestions: vec![
            "Show February calendar".into(),
            "Show September holidays".into(),
            format!("Recommend free weekdays in {}", month_name(target_month)),
        ],
    }
}

fn handle_briefing_or_project_query(
    _raw: &str,
    lower: &str,
    projects: &[ProjectOverview],
    all_plans: &[PlanItem],
    all_goals: &[AnnualGoal],
    selected_project_id: Option<Uuid>,
) -> AgentResponse {
    if let Some(proj) = find_matching_project(lower, projects).or_else(|| {
        if contains_any(lower, &["this project", "current project"]) {
            selected_project_id.and_then(|id| projects.iter().find(|p| p.project.id == id))
        } else {
            None
        }
    }) {
        let next_ms = proj
            .next_milestone
            .as_ref()
            .map(|m| format!("Next key milestone: **{} ({})**.", m.title, m.date))
            .unwrap_or_else(|| "All milestones completed!".into());

        let mut cards = vec![project_to_card(proj)];
        for m in all_plans
            .iter()
            .filter(|p| p.project_id == Some(proj.project.id) && p.status != GoalStatus::Done)
            .take(3)
        {
            cards.push(plan_to_card(m, projects));
        }

        return AgentResponse {
            reply: format!(
                "**[{}] {}** Briefing: {}/{} tasks completed (**{}%**), milestones {}/{}. {}",
                proj.project.code,
                proj.project.name,
                proj.done_count,
                proj.total_plans,
                proj.completion_rate,
                proj.done_milestone_count,
                proj.milestone_count,
                next_ms
            ),
            intent: "project_briefing".into(),
            engine: "local".into(),
            mutated: false,
            cards,
            actions: vec![
                AgentUiAction::SwitchView {
                    view: "projects".into(),
                },
                AgentUiAction::FocusProject {
                    project_id: proj.project.id.to_string(),
                },
            ],
            suggestions: vec![
                format!("Push {} plans back 3 days", proj.project.code),
                format!("Add milestone Check-in for {} on March 20", proj.project.code),
                "Briefing on all projects".into(),
            ],
        };
    }

    if contains_any(lower, &["milestone", "milestones"]) {
        let upcoming: Vec<&PlanItem> = all_plans
            .iter()
            .filter(|p| p.is_milestone && p.status != GoalStatus::Done)
            .take(5)
            .collect();
        let first_year = upcoming.first().map(|m| m.date.year()).unwrap_or(TARGET_YEAR);
        let first_month = upcoming.first().map(|m| m.date.month()).unwrap_or(1);
        return AgentResponse {
            reply: format!(
                "You have **{} upcoming key milestone(s)** sorted chronologically!",
                upcoming.len()
            ),
            intent: "upcoming_milestones".into(),
            engine: "local".into(),
            mutated: false,
            cards: upcoming.iter().map(|m| plan_to_card(m, projects)).collect(),
            actions: vec![
                AgentUiAction::SwitchView {
                    view: "calendar".into(),
                },
                AgentUiAction::FocusMonth {
                    year: first_year,
                    month: first_month,
                    project_id: None,
                    milestone_only: Some(true),
                },
            ],
            suggestions: vec![
                "Open 2027 roadmap".into(),
                "Briefing on all projects".into(),
            ],
        };
    }

    let avg_goal = if all_goals.is_empty() {
        0
    } else {
        (all_goals.iter().map(|g| g.progress as u32).sum::<u32>() / all_goals.len() as u32) as u8
    };
    let done_plans = all_plans
        .iter()
        .filter(|p| p.status == GoalStatus::Done)
        .count();

    AgentResponse {
        reply: format!(
            "**Blue Santa hat Overview (hack-mas 2026 -> 2027)**: {} projects, {}/{} tasks completed, and **{}%** average goal progress. Click any card below to inspect its Kanban workspace!",
            projects.len(),
            done_plans,
            all_plans.len(),
            avg_goal
        ),
        intent: "overall_briefing".into(),
        engine: "local".into(),
        mutated: false,
        cards: projects.iter().map(project_to_card).collect(),
        actions: vec![AgentUiAction::SwitchView {
            view: "projects".into(),
        }],
        suggestions: vec![
            "Show upcoming milestones".into(),
            "Open 2027 roadmap".into(),
            "Recommend free weekdays in February".into(),
        ],
    }
}

fn handle_calendar_query_or_nav(
    raw: &str,
    lower: &str,
    anchor: NaiveDate,
    projects: &[ProjectOverview],
    all_plans: &[PlanItem],
) -> AgentResponse {
    if lower.contains("roadmap") || (lower.contains("goal") && extract_month(lower).is_none()) {
        return AgentResponse {
            reply: "Opened the **2026–2027 Annual Roadmap & Quarterly Goals** view!".into(),
            intent: "open_roadmap".into(),
            engine: "local".into(),
            mutated: false,
            cards: projects.iter().map(project_to_card).collect(),
            actions: vec![AgentUiAction::SwitchView {
                view: "roadmap".into(),
            }],
            suggestions: vec![
                "Set Q1 goal progress to 80%".into(),
                "Show January schedule".into(),
            ],
        };
    }

    let matched_project = find_matching_project(lower, projects);
    let milestone_only = lower.contains("milestone");

    if let Some(exact_date) = parse_date_from_text(raw, anchor) {
        let day_plans: Vec<&PlanItem> = all_plans
            .iter()
            .filter(|p| {
                p.date == exact_date
                    && matched_project
                        .map(|mp| p.project_id == Some(mp.project.id))
                        .unwrap_or(true)
            })
            .collect();
        return AgentResponse {
            reply: format!(
                "Focused calendar on **{}** — **{} task(s)** scheduled.",
                exact_date.format("%Y-%m-%d"),
                day_plans.len()
            ),
            intent: "query_date".into(),
            engine: "local".into(),
            mutated: false,
            cards: day_plans.iter().map(|p| plan_to_card(p, projects)).collect(),
            actions: vec![
                AgentUiAction::SwitchView {
                    view: "calendar".into(),
                },
                AgentUiAction::FocusDate {
                    year: exact_date.year(),
                    month: exact_date.month(),
                    date: exact_date.format("%Y-%m-%d").to_string(),
                    project_id: matched_project.map(|p| p.project.id.to_string()),
                },
            ],
            suggestions: vec![
                format!("Add task on {}", exact_date.format("%Y-%m-%d")),
                format!("Show {} schedule", month_name(exact_date.month())),
            ],
        };
    }

    let target_year = if lower.contains("2026") || lower.contains("hack-mas") {
        HACKMAS_YEAR
    } else if extract_month(lower).is_some() {
        TARGET_YEAR
    } else {
        anchor.year()
    };

    let month = extract_month(lower)
        .or_else(|| {
            if lower.contains("hack-mas") {
                Some(12)
            } else if lower.contains("next month") {
                Some(if anchor.month() == 12 {
                    1
                } else {
                    anchor.month() + 1
                })
            } else if lower.contains("prev month") || lower.contains("previous month") {
                Some(if anchor.month() == 1 {
                    12
                } else {
                    anchor.month() - 1
                })
            } else {
                Some(anchor.month())
            }
        })
        .unwrap_or(1);

    let month_plans: Vec<&PlanItem> = all_plans
        .iter()
        .filter(|p| {
            p.date.year() == target_year
                && p.date.month() == month
                && matched_project
                    .map(|mp| p.project_id == Some(mp.project.id))
                    .unwrap_or(true)
                && (!milestone_only || p.is_milestone)
        })
        .collect();

    let proj_desc = matched_project
        .map(|p| format!(" [{}]", p.project.code))
        .unwrap_or_default();
    let ms_desc = if milestone_only {
        " (Milestones only)"
    } else {
        ""
    };

    AgentResponse {
        reply: format!(
            "Focused calendar on **{} {}**{}{} — **{} task(s)** scheduled.",
            month_name(month),
            target_year,
            proj_desc,
            ms_desc,
            month_plans.len()
        ),
        intent: "query_month".into(),
        engine: "local".into(),
        mutated: false,
        cards: month_plans
            .iter()
            .take(5)
            .map(|p| plan_to_card(p, projects))
            .collect(),
        actions: vec![
            AgentUiAction::SwitchView {
                view: "calendar".into(),
            },
            AgentUiAction::FocusMonth {
                year: target_year,
                month,
                project_id: matched_project.map(|p| p.project.id.to_string()),
                milestone_only: Some(milestone_only),
            },
        ],
        suggestions: vec![
            format!("Recommend free weekdays in {}", month_name(month)),
            format!("Push all {} plans back 1 week", month_name(month)),
            format!("Show {} holidays", month_name(month)),
        ],
    }
}

fn shared_llm_http_client() -> Option<&'static reqwest::Client> {
    static CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(StdDuration::from_secs(12))
                .build()
                .ok()
        })
        .as_ref()
}

async fn try_hybrid_llm_assist(
    pool: &SqlitePool,
    prompt: &str,
    projects: &[ProjectOverview],
    plans: &[PlanItem],
    goals: &[AnnualGoal],
) -> Option<String> {
    let gemini_key = std::env::var("GEMINI_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let openai_key = std::env::var("OPENAI_API_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty());

    if gemini_key.is_none() && openai_key.is_none() {
        return None;
    }

    let history = db::list_agent_messages(pool, 6).await.unwrap_or_default();
    let history_text: String = history
        .iter()
        .map(|m| format!("{}: {}", m.role, m.content))
        .collect::<Vec<_>>()
        .join("\n");

    let proj_summary: String = projects
        .iter()
        .map(|p| {
            format!(
                "- [{}] {} ({:?}, {}%, due: {})",
                p.project.code,
                p.project.name,
                p.project.status,
                p.completion_rate,
                p.project
                    .target_date
                    .map(|d| d.to_string())
                    .unwrap_or_else(|| "TBD".into())
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    let upcoming_plans: String = plans
        .iter()
        .filter(|p| p.status != GoalStatus::Done)
        .take(12)
        .map(|p| {
            format!(
                "- {} {} ({:?}{})",
                p.date,
                p.title,
                p.status,
                if p.is_milestone { ", Milestone" } else { "" }
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    let goals_summary: String = goals
        .iter()
        .map(|g| format!("- {} {} ({}%)", quarter_label(g.quarter), g.title, g.progress))
        .collect::<Vec<_>>()
        .join("\n");

    let system_context = format!(
        "You are 'Blue Hat Agent', the concise and helpful AI assistant for 'Blue Santa hat' (built for hack-mas 2026 -> 2027 project & calendar planning).\n\
        Use the live workspace snapshot below to answer in 3-5 clear English sentences.\n\n\
        [Projects]\n{proj_summary}\n\n[Active/Planned Tasks]\n{upcoming_plans}\n\n[Annual & Quarterly Goals]\n{goals_summary}\n\n[Recent Chat]\n{history_text}"
    );

    let client = shared_llm_http_client()?;

    if let Some(key) = gemini_key {
        let model =
            std::env::var("GEMINI_MODEL").unwrap_or_else(|_| "gemini-2.5-flash".to_string());
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
            model
        );
        let body = json!({
            "system_instruction": { "parts": [{ "text": system_context }] },
            "contents": [{ "role": "user", "parts": [{ "text": prompt }] }]
        });
        match client
            .post(url)
            .header("x-goog-api-key", key)
            .json(&body)
            .send()
            .await
        {
            Ok(res) if res.status().is_success() => {
                let val: serde_json::Value = res.json().await.ok()?;
                return val["candidates"][0]["content"]["parts"][0]["text"]
                    .as_str()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
            }
            Ok(res) => {
                tracing::warn!("Gemini hybrid LLM error: status={}", res.status());
                return None;
            }
            Err(err) => {
                tracing::warn!("Gemini hybrid LLM request failed: {:?}", err);
                return None;
            }
        }
    }

    if let Some(key) = openai_key {
        let base_url = std::env::var("OPENAI_BASE_URL")
            .unwrap_or_else(|_| "https://api.openai.com/v1".to_string());
        let model = std::env::var("OPENAI_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_string());
        let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
        let body = json!({
            "model": model,
            "messages": [
                { "role": "system", "content": system_context },
                { "role": "user", "content": prompt }
            ],
            "temperature": 0.4
        });
        match client.post(url).bearer_auth(key).json(&body).send().await {
            Ok(res) if res.status().is_success() => {
                let val: serde_json::Value = res.json().await.ok()?;
                return val["choices"][0]["message"]["content"]
                    .as_str()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
            }
            Ok(res) => {
                tracing::warn!("OpenAI hybrid LLM error: status={}", res.status());
                return None;
            }
            Err(err) => {
                tracing::warn!("OpenAI hybrid LLM request failed: {:?}", err);
                return None;
            }
        }
    }

    None
}

/* ==================== CARD BUILDERS ==================== */

fn project_to_card(p: &ProjectOverview) -> AgentCard {
    AgentCard {
        kind: "project".into(),
        title: format!("[{}] {}", p.project.code, p.project.name),
        subtitle: Some(format!(
            "Tasks {}/{} done · ★ Milestones {}/{}",
            p.done_count, p.total_plans, p.done_milestone_count, p.milestone_count
        )),
        badge: Some(format!("{}%", p.completion_rate)),
        color: Some(p.project.color.clone()),
        date: p.project.target_date.map(|d| d.format("%Y-%m-%d").to_string()),
        project_id: Some(p.project.id.to_string()),
        progress: Some(p.completion_rate),
        prompt_action: None,
    }
}

fn plan_to_card(item: &PlanItem, projects: &[ProjectOverview]) -> AgentCard {
    let proj = item
        .project_id
        .and_then(|pid| projects.iter().find(|p| p.project.id == pid));
    AgentCard {
        kind: if item.is_milestone { "milestone" } else { "plan" }.into(),
        title: format!("{}{}", if item.is_milestone { "★ " } else { "" }, item.title),
        subtitle: Some(format!(
            "{} · {} · {}",
            item.date.format("%Y-%m-%d"),
            proj.map(|p| format!("[{}]", p.project.code))
                .unwrap_or_else(|| "General".into()),
            match item.status {
                GoalStatus::Planned => "Planned",
                GoalStatus::InProgress => "In Progress",
                GoalStatus::Done => "Done",
            }
        )),
        badge: Some(if item.is_milestone { "Milestone" } else { &item.category }.into()),
        color: Some(
            proj.map(|p| p.project.color.clone())
                .unwrap_or_else(|| "#38bdf8".into()),
        ),
        date: Some(item.date.format("%Y-%m-%d").to_string()),
        project_id: item.project_id.map(|u| u.to_string()),
        progress: None,
        prompt_action: None,
    }
}

fn month_name(m: u32) -> &'static str {
    match m {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "Month",
    }
}

fn weekday_en(wd: Weekday) -> &'static str {
    match wd {
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
        Weekday::Sun => "Sun",
    }
}

fn quarter_label(q: u8) -> &'static str {
    match q {
        0 => "Annual",
        1 => "Q1",
        2 => "Q2",
        3 => "Q3",
        4 => "Q4",
        _ => "Quarter",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_english_date_and_holiday_parsing() {
        let anchor = NaiveDate::from_ymd_opt(2027, 1, 10).unwrap();
        assert_eq!(
            parse_date_from_text("Add deploy check on March 15", anchor),
            NaiveDate::from_ymd_opt(2027, 3, 15)
        );
        assert_eq!(
            parse_date_from_text("Schedule code review tomorrow", anchor),
            NaiveDate::from_ymd_opt(2027, 1, 11)
        );
        assert_eq!(
            parse_date_from_text("Add family dinner on Chuseok", anchor),
            NaiveDate::from_ymd_opt(2027, 9, 15)
        );
        assert_eq!(
            parse_date_from_text("Add closing audit at end of February", anchor),
            NaiveDate::from_ymd_opt(2027, 2, 28)
        );
    }

    #[test]
    fn test_month_range_and_recurrence_parsing() {
        let (s, e) = parse_month_range("Create project from April to July").unwrap();
        assert_eq!(s, NaiveDate::from_ymd_opt(2027, 4, 1).unwrap());
        assert_eq!(e, NaiveDate::from_ymd_opt(2027, 7, 31).unwrap());

        let (freq, count) = detect_recurrence("add weekly standup 4 times starting jan 5");
        assert_eq!(freq, RepeatFrequency::Weekly);
        assert_eq!(count, Some(4));
    }
}
