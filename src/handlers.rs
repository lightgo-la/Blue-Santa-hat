use crate::{
    agent::{self, AgentRequest, AgentResponse},
    auth::AuthConfig,
    calendar::{
        expand_recurrence_dates, get_month_meta, holidays_for_month, holidays_for_year_month,
        is_valid_planner_date, HACKMAS_YEAR, TARGET_YEAR,
    },
    db, export,
    models::{
        AgentChatRecord, AnnualGoal, AppConfigResponse, CalendarQuery, CreateGoalRequest,
        CreatePlanRequest, CreateProjectRequest, GoalStatus, IcsExportQuery, ImportQuery,
        ImportResult, MonthCalendarResponse, PlanFilter, PlanItem, PlanQuery, Priority, Project,
        ProjectDetailResponse, ProjectOverview, ProjectStatus, UpdateGoalRequest,
        UpdatePlanRequest, UpdatePlanStatusRequest, UpdateProjectRequest, WorkspaceBackup,
        YearSummary,
    },
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use sqlx::SqlitePool;
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub auth: AuthConfig,
}

pub enum ApiError {
    BadRequest(String),
    NotFound(String),
    Internal(String),
}

impl From<sqlx::Error> for ApiError {
    fn from(err: sqlx::Error) -> Self {
        tracing::error!("Database error: {:?}", err);
        ApiError::Internal("A database error occurred while processing your request.".to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            ApiError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg),
            ApiError::NotFound(msg) => (StatusCode::NOT_FOUND, msg),
            ApiError::Internal(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}

const MAX_PROJECT_NAME_CHARS: usize = 120;
const MAX_PROJECT_CODE_CHARS: usize = 8;
const MAX_TITLE_CHARS: usize = 200;
const MAX_CATEGORY_CHARS: usize = 40;
const MAX_NOTE_CHARS: usize = 4_000;
const MAX_BACKUP_ITEMS: usize = 10_000;

fn is_valid_hex_color(s: &str) -> bool {
    let bytes = s.as_bytes();
    (bytes.len() == 4 || bytes.len() == 7)
        && bytes[0] == b'#'
        && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

pub async fn health_check(State(state): State<AppState>) -> Result<Json<serde_json::Value>, ApiError> {
    db::health_check(&state.pool).await?;
    Ok(Json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "year": TARGET_YEAR
    })))
}

pub async fn get_config(State(state): State<AppState>) -> Json<AppConfigResponse> {
    Json(AppConfigResponse {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        auth_enabled: state.auth.is_enabled(),
        llm_mode: agent::detect_llm_mode(),
    })
}

pub async fn get_summary(State(state): State<AppState>) -> Result<Json<YearSummary>, ApiError> {
    let summary = db::get_year_summary(&state.pool).await?;
    Ok(Json(summary))
}

pub async fn get_calendar_month(
    State(state): State<AppState>,
    Path(month): Path<u32>,
    Query(query): Query<CalendarQuery>,
) -> Result<Json<MonthCalendarResponse>, ApiError> {
    let meta = get_month_meta(TARGET_YEAR, month)
        .ok_or_else(|| ApiError::BadRequest("Month must be between 1 and 12.".into()))?;

    let holidays = holidays_for_month(month);
    let plans = db::list_plans_for_month(
        &state.pool,
        TARGET_YEAR,
        month,
        query.project_id,
        query.milestone_only.unwrap_or(false),
    )
    .await?;

    Ok(Json(MonthCalendarResponse {
        year: meta.year,
        month: meta.month,
        first_weekday: meta.first_weekday,
        days_in_month: meta.days_in_month,
        holidays,
        plans,
    }))
}

pub async fn get_calendar_year_month(
    State(state): State<AppState>,
    Path((year, month)): Path<(i32, u32)>,
    Query(query): Query<CalendarQuery>,
) -> Result<Json<MonthCalendarResponse>, ApiError> {
    let allowed = (year == HACKMAS_YEAR && month == 12)
        || (year == TARGET_YEAR && (1..=12).contains(&month));
    if !allowed {
        return Err(ApiError::BadRequest(
            "Supported calendar months are 2026-12 and 2027-01 through 2027-12.".into(),
        ));
    }

    let meta = get_month_meta(year, month)
        .ok_or_else(|| ApiError::BadRequest("Invalid year or month.".into()))?;
    let holidays = holidays_for_year_month(year, month);
    let plans = db::list_plans_for_month(
        &state.pool,
        year,
        month,
        query.project_id,
        query.milestone_only.unwrap_or(false),
    )
    .await?;

    Ok(Json(MonthCalendarResponse {
        year: meta.year,
        month: meta.month,
        first_weekday: meta.first_weekday,
        days_in_month: meta.days_in_month,
        holidays,
        plans,
    }))
}

pub async fn list_projects(
    State(state): State<AppState>,
) -> Result<Json<Vec<ProjectOverview>>, ApiError> {
    let projects = db::list_projects_overview(&state.pool).await?;
    Ok(Json(projects))
}

pub async fn get_project_detail(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ProjectDetailResponse>, ApiError> {
    let project = db::get_project(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Project not found.".into()))?;

    let overview = db::build_project_overview(&state.pool, project).await?;
    let plans = db::list_plans(
        &state.pool,
        &PlanFilter {
            project_id: Some(id),
            ..Default::default()
        },
    )
    .await?;
    let goals = db::list_goals(&state.pool, Some(id)).await?;

    Ok(Json(ProjectDetailResponse {
        overview,
        plans,
        goals,
    }))
}

pub async fn create_project(
    State(state): State<AppState>,
    Json(payload): Json<CreateProjectRequest>,
) -> Result<(StatusCode, Json<ProjectOverview>), ApiError> {
    let name = payload.name.trim();
    if name.is_empty() {
        return Err(ApiError::BadRequest("Please enter a project name.".into()));
    }
    if name.chars().count() > MAX_PROJECT_NAME_CHARS {
        return Err(ApiError::BadRequest(
            "Project name must be 120 characters or fewer.".into(),
        ));
    }
    if let Some(ref desc) = payload.description {
        if desc.trim().chars().count() > MAX_NOTE_CHARS {
            return Err(ApiError::BadRequest(
                "Project description must be 4,000 characters or fewer.".into(),
            ));
        }
    }

    let raw_code = payload.code.trim();
    let code = if raw_code.is_empty() {
        name.chars()
            .filter(|c| !c.is_whitespace())
            .take(4)
            .collect::<String>()
            .to_uppercase()
    } else {
        raw_code.chars().take(8).collect::<String>().to_uppercase()
    };

    let color = payload
        .color
        .as_deref()
        .map(str::trim)
        .filter(|c| is_valid_hex_color(c))
        .unwrap_or("#38bdf8")
        .to_string();

    if let Some(s) = payload.start_date {
        if !is_valid_planner_date(s) {
            return Err(ApiError::BadRequest(
                "Project start date must be between 2026-12-01 and 2027-12-31.".into(),
            ));
        }
    }
    if let Some(t) = payload.target_date {
        if !is_valid_planner_date(t) {
            return Err(ApiError::BadRequest(
                "Project target date must be between 2026-12-01 and 2027-12-31.".into(),
            ));
        }
    }
    if let (Some(s), Some(t)) = (payload.start_date, payload.target_date) {
        if t < s {
            return Err(ApiError::BadRequest(
                "Target date cannot be earlier than start date.".into(),
            ));
        }
    }

    let project = Project {
        id: Uuid::new_v4(),
        name: name.to_string(),
        code,
        color,
        status: payload.status.unwrap_or(ProjectStatus::Active),
        start_date: payload.start_date,
        target_date: payload.target_date,
        description: payload
            .description
            .map(|d| d.trim().to_string())
            .filter(|d| !d.is_empty()),
    };

    db::create_project(&state.pool, &project).await?;
    let overview = db::build_project_overview(&state.pool, project).await?;
    Ok((StatusCode::CREATED, Json(overview)))
}

pub async fn update_project(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateProjectRequest>,
) -> Result<Json<ProjectOverview>, ApiError> {
    let mut existing = db::get_project(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Project not found.".into()))?;

    if let Some(name) = payload.name {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(ApiError::BadRequest(
                "Project name cannot be empty.".into(),
            ));
        }
        if trimmed.chars().count() > MAX_PROJECT_NAME_CHARS {
            return Err(ApiError::BadRequest(
                "Project name must be 120 characters or fewer.".into(),
            ));
        }
        existing.name = trimmed.to_string();
    }
    if let Some(code) = payload.code {
        let trimmed = code.trim();
        if trimmed.is_empty() {
            return Err(ApiError::BadRequest(
                "Project code cannot be empty.".into(),
            ));
        }
        existing.code = trimmed
            .chars()
            .take(MAX_PROJECT_CODE_CHARS)
            .collect::<String>()
            .to_uppercase();
    }
    if let Some(color) = payload.color {
        let trimmed = color.trim();
        if !is_valid_hex_color(trimmed) {
            return Err(ApiError::BadRequest(
                "Invalid HEX color format.".into(),
            ));
        }
        existing.color = trimmed.to_string();
    }
    if let Some(status) = payload.status {
        existing.status = status;
    }
    if let Some(start_date) = payload.start_date {
        existing.start_date = start_date;
    }
    if let Some(target_date) = payload.target_date {
        existing.target_date = target_date;
    }
    if let Some(s) = existing.start_date {
        if !is_valid_planner_date(s) {
            return Err(ApiError::BadRequest(
                "Project start date must be between 2026-12-01 and 2027-12-31.".into(),
            ));
        }
    }
    if let Some(t) = existing.target_date {
        if !is_valid_planner_date(t) {
            return Err(ApiError::BadRequest(
                "Project target date must be between 2026-12-01 and 2027-12-31.".into(),
            ));
        }
    }
    if let (Some(s), Some(t)) = (existing.start_date, existing.target_date) {
        if t < s {
            return Err(ApiError::BadRequest(
                "Target date cannot be earlier than start date.".into(),
            ));
        }
    }
    if let Some(description_opt) = payload.description {
        match description_opt {
            None => existing.description = None,
            Some(description) => {
                let trimmed = description.trim();
                if trimmed.chars().count() > MAX_NOTE_CHARS {
                    return Err(ApiError::BadRequest(
                        "Project description must be 4,000 characters or fewer.".into(),
                    ));
                }
                existing.description = if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                };
            }
        }
    }

    db::update_project(&state.pool, &existing).await?;
    let overview = db::build_project_overview(&state.pool, existing).await?;
    Ok(Json(overview))
}

pub async fn delete_project(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let deleted = db::delete_project(&state.pool, id).await?;
    if !deleted {
        return Err(ApiError::NotFound("Project not found.".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_plans(
    State(state): State<AppState>,
    Query(query): Query<PlanQuery>,
) -> Result<Json<Vec<PlanItem>>, ApiError> {
    if let Some(m) = query.month {
        if !(1..=12).contains(&m) {
            return Err(ApiError::BadRequest("Month must be between 1 and 12.".into()));
        }
    }

    let plans = db::list_plans(
        &state.pool,
        &PlanFilter {
            date: query.date,
            month: query.month,
            category: query.category.as_deref(),
            status: query.status.as_deref(),
            project_id: query.project_id,
            milestone_only: query.milestone_only.unwrap_or(false),
            search: query.q.as_deref(),
        },
    )
    .await?;

    Ok(Json(plans))
}

pub async fn create_plan(
    State(state): State<AppState>,
    Json(payload): Json<CreatePlanRequest>,
) -> Result<Response, ApiError> {
    let title = payload.title.trim();
    if title.is_empty() {
        return Err(ApiError::BadRequest("Please enter a task/plan title.".into()));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(ApiError::BadRequest(
            "Task title must be 200 characters or fewer.".into(),
        ));
    }
    if !is_valid_planner_date(payload.date) {
        return Err(ApiError::BadRequest(
            "Date must be within 2026-12-01 ~ 2027-12-31.".into(),
        ));
    }

    let category = payload.category.trim();
    let category = if category.is_empty() { "Dev" } else { category };
    if category.chars().count() > MAX_CATEGORY_CHARS {
        return Err(ApiError::BadRequest(
            "Category must be 40 characters or fewer.".into(),
        ));
    }
    if let Some(ref n) = payload.note {
        if n.trim().chars().count() > MAX_NOTE_CHARS {
            return Err(ApiError::BadRequest(
                "Note must be 4,000 characters or fewer.".into(),
            ));
        }
    }

    if let Some(pid) = payload.project_id {
        if db::get_project(&state.pool, pid).await?.is_none() {
            return Err(ApiError::BadRequest(
                "Linked project not found.".into(),
            ));
        }
    }

    let note = payload
        .note
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());

    let dates = expand_recurrence_dates(payload.date, &payload.repeat, payload.repeat_count);
    let status = payload.status.unwrap_or(GoalStatus::Planned);
    let priority = payload.priority.unwrap_or(Priority::Medium);

    let items: Vec<PlanItem> = dates
        .iter()
        .enumerate()
        .map(|(idx, &d)| PlanItem {
            id: Uuid::new_v4(),
            date: d,
            title: if dates.len() > 1 {
                format!("{} ({}/{})", title, idx + 1, dates.len())
            } else {
                title.to_string()
            },
            category: category.to_string(),
            status: status.clone(),
            priority: priority.clone(),
            is_milestone: payload.is_milestone,
            project_id: payload.project_id,
            note: note.clone(),
        })
        .collect();

    if items.len() == 1 {
        db::create_plan(&state.pool, &items[0]).await?;
    } else {
        db::create_plans_batch(&state.pool, &items).await?;
    }

    let mut res = (StatusCode::CREATED, Json(items[0].clone())).into_response();
    if let Ok(hv) = HeaderValue::from_str(&items.len().to_string()) {
        res.headers_mut().insert("x-created-count", hv);
    }
    Ok(res)
}

pub async fn update_plan(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdatePlanRequest>,
) -> Result<Json<PlanItem>, ApiError> {
    let mut existing = db::get_plan(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Task/plan not found.".into()))?;

    if let Some(date) = payload.date {
        if !is_valid_planner_date(date) {
            return Err(ApiError::BadRequest(
                "Date must be within 2026-12-01 ~ 2027-12-31.".into(),
            ));
        }
        existing.date = date;
    }
    if let Some(title) = payload.title {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(ApiError::BadRequest(
                "Task title cannot be empty.".into(),
            ));
        }
        if trimmed.chars().count() > MAX_TITLE_CHARS {
            return Err(ApiError::BadRequest(
                "Task title must be 200 characters or fewer.".into(),
            ));
        }
        existing.title = trimmed.to_string();
    }
    if let Some(category) = payload.category {
        let trimmed = category.trim();
        if trimmed.is_empty() {
            return Err(ApiError::BadRequest(
                "Category cannot be empty.".into(),
            ));
        }
        if trimmed.chars().count() > MAX_CATEGORY_CHARS {
            return Err(ApiError::BadRequest(
                "Category must be 40 characters or fewer.".into(),
            ));
        }
        existing.category = trimmed.to_string();
    }
    if let Some(status) = payload.status {
        existing.status = status;
    }
    if let Some(priority) = payload.priority {
        existing.priority = priority;
    }
    if let Some(is_milestone) = payload.is_milestone {
        existing.is_milestone = is_milestone;
    }
    if let Some(project_id) = payload.project_id {
        if let Some(pid) = project_id {
            if db::get_project(&state.pool, pid).await?.is_none() {
                return Err(ApiError::BadRequest(
                    "Linked project not found.".into(),
                ));
            }
        }
        existing.project_id = project_id;
    }
    if let Some(note_opt) = payload.note {
        match note_opt {
            None => existing.note = None,
            Some(note) => {
                let trimmed = note.trim();
                if trimmed.chars().count() > MAX_NOTE_CHARS {
                    return Err(ApiError::BadRequest(
                        "Note must be 4,000 characters or fewer.".into(),
                    ));
                }
                existing.note = if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                };
            }
        }
    }

    db::update_plan(&state.pool, &existing).await?;
    Ok(Json(existing))
}

pub async fn update_plan_status(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdatePlanStatusRequest>,
) -> Result<Json<PlanItem>, ApiError> {
    let mut existing = db::get_plan(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Task/plan not found.".into()))?;

    existing.status = payload.status;
    db::update_plan(&state.pool, &existing).await?;
    Ok(Json(existing))
}

pub async fn delete_plan(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let deleted = db::delete_plan(&state.pool, id).await?;
    if !deleted {
        return Err(ApiError::NotFound("Task/plan not found.".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_goals(State(state): State<AppState>) -> Result<Json<Vec<AnnualGoal>>, ApiError> {
    let goals = db::list_goals(&state.pool, None).await?;
    Ok(Json(goals))
}

pub async fn create_goal(
    State(state): State<AppState>,
    Json(payload): Json<CreateGoalRequest>,
) -> Result<(StatusCode, Json<AnnualGoal>), ApiError> {
    let title = payload.title.trim();
    if title.is_empty() {
        return Err(ApiError::BadRequest("Please enter a goal title.".into()));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(ApiError::BadRequest(
            "Goal title must be 200 characters or fewer.".into(),
        ));
    }
    if payload.quarter > 4 {
        return Err(ApiError::BadRequest(
            "Quarter must be between 0 (Annual) and 4.".into(),
        ));
    }
    if payload.progress > 100 {
        return Err(ApiError::BadRequest(
            "Progress must be between 0 and 100.".into(),
        ));
    }
    if let Some(ref n) = payload.note {
        if n.trim().chars().count() > MAX_NOTE_CHARS {
            return Err(ApiError::BadRequest(
                "Goal note must be 4,000 characters or fewer.".into(),
            ));
        }
    }

    if let Some(pid) = payload.project_id {
        if db::get_project(&state.pool, pid).await?.is_none() {
            return Err(ApiError::BadRequest(
                "Linked project not found.".into(),
            ));
        }
    }

    let note = payload
        .note
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());

    let goal = AnnualGoal {
        id: Uuid::new_v4(),
        quarter: payload.quarter,
        title: title.to_string(),
        progress: payload.progress.min(100),
        project_id: payload.project_id,
        note,
    };

    db::create_goal(&state.pool, &goal).await?;
    Ok((StatusCode::CREATED, Json(goal)))
}

pub async fn update_goal(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateGoalRequest>,
) -> Result<Json<AnnualGoal>, ApiError> {
    let mut existing = db::get_goal(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("Goal not found.".into()))?;

    if let Some(quarter) = payload.quarter {
        if quarter > 4 {
            return Err(ApiError::BadRequest(
                "Quarter must be between 0 (Annual) and 4.".into(),
            ));
        }
        existing.quarter = quarter;
    }
    if let Some(title) = payload.title {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(ApiError::BadRequest(
                "Goal title cannot be empty.".into(),
            ));
        }
        if trimmed.chars().count() > MAX_TITLE_CHARS {
            return Err(ApiError::BadRequest(
                "Goal title must be 200 characters or fewer.".into(),
            ));
        }
        existing.title = trimmed.to_string();
    }
    if let Some(progress) = payload.progress {
        if progress > 100 {
            return Err(ApiError::BadRequest(
                "Progress must be between 0 and 100.".into(),
            ));
        }
        existing.progress = progress;
    }
    if let Some(project_id) = payload.project_id {
        if let Some(pid) = project_id {
            if db::get_project(&state.pool, pid).await?.is_none() {
                return Err(ApiError::BadRequest(
                    "Linked project not found.".into(),
                ));
            }
        }
        existing.project_id = project_id;
    }
    if let Some(note_opt) = payload.note {
        match note_opt {
            None => existing.note = None,
            Some(note) => {
                let trimmed = note.trim();
                if trimmed.chars().count() > MAX_NOTE_CHARS {
                    return Err(ApiError::BadRequest(
                        "Goal note must be 4,000 characters or fewer.".into(),
                    ));
                }
                existing.note = if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                };
            }
        }
    }

    db::update_goal(&state.pool, &existing).await?;
    Ok(Json(existing))
}

pub async fn delete_goal(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let deleted = db::delete_goal(&state.pool, id).await?;
    if !deleted {
        return Err(ApiError::NotFound("Goal not found.".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

/* ==================== AGENT & CHAT HISTORY ==================== */

pub async fn agent_assist(
    State(state): State<AppState>,
    Json(payload): Json<AgentRequest>,
) -> Result<Json<AgentResponse>, ApiError> {
    if payload.prompt.chars().count() > 1000 {
        return Err(ApiError::BadRequest(
            "Prompt must be 1,000 characters or fewer.".into(),
        ));
    }
    let response = agent::process_prompt(&state.pool, payload).await?;
    Ok(Json(response))
}

pub async fn list_agent_history(
    State(state): State<AppState>,
) -> Result<Json<Vec<AgentChatRecord>>, ApiError> {
    let records = db::list_agent_messages(&state.pool, 60).await?;
    Ok(Json(records))
}

pub async fn clear_agent_history(State(state): State<AppState>) -> Result<StatusCode, ApiError> {
    db::clear_agent_messages(&state.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

/* ==================== EXPORT / BACKUP / RESTORE ==================== */

pub async fn export_ics(
    State(state): State<AppState>,
    Query(query): Query<IcsExportQuery>,
) -> Result<Response, ApiError> {
    let milestone_only = query.milestone_only.unwrap_or(false);
    let plans = db::list_plans(
        &state.pool,
        &PlanFilter {
            project_id: query.project_id,
            milestone_only,
            ..Default::default()
        },
    )
    .await?;
    let projects = db::list_raw_projects(&state.pool).await?;
    let include_holidays = query
        .include_holidays
        .unwrap_or(query.project_id.is_none() && !milestone_only);
    let ics = export::build_ics_calendar(&plans, &projects, include_holidays);

    let mut res = (StatusCode::OK, ics).into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/calendar; charset=utf-8"),
    );
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"blue-santa-hat-2027.ics\""),
    );
    Ok(res)
}

pub async fn export_json(State(state): State<AppState>) -> Result<Response, ApiError> {
    let backup = db::export_workspace(&state.pool).await?;
    let body = serde_json::to_string_pretty(&backup)
        .map_err(|_| ApiError::Internal("Failed to serialize workspace backup.".into()))?;

    let mut res = (StatusCode::OK, body).into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"blue-santa-hat-backup.json\""),
    );
    Ok(res)
}

pub async fn import_json(
    State(state): State<AppState>,
    Query(query): Query<ImportQuery>,
    Json(payload): Json<WorkspaceBackup>,
) -> Result<Json<ImportResult>, ApiError> {
    let replace_existing = query
        .mode
        .as_deref()
        .map(|m| m.eq_ignore_ascii_case("replace"))
        .unwrap_or(false);

    if payload.projects.len() > MAX_BACKUP_ITEMS
        || payload.plans.len() > MAX_BACKUP_ITEMS
        || payload.goals.len() > MAX_BACKUP_ITEMS
        || payload.agent_messages.len() > MAX_BACKUP_ITEMS
    {
        return Err(ApiError::BadRequest(
            "Backup file exceeds maximum allowed item count (10,000).".into(),
        ));
    }

    // Validate project references and planner date constraints before running transaction
    let mut valid_project_ids: HashSet<Uuid> = if replace_existing {
        HashSet::new()
    } else {
        db::list_raw_projects(&state.pool)
            .await?
            .into_iter()
            .map(|p| p.id)
            .collect()
    };

    for p in &payload.projects {
        let name = p.name.trim();
        let code = p.code.trim();
        if name.is_empty() || name.chars().count() > MAX_PROJECT_NAME_CHARS {
            return Err(ApiError::BadRequest(
                "Backup contains an empty or >120-char project name.".into(),
            ));
        }
        if code.is_empty() || code.chars().count() > MAX_PROJECT_CODE_CHARS {
            return Err(ApiError::BadRequest(
                "Backup contains an empty or >8-char project code.".into(),
            ));
        }
        if let Some(ref desc) = p.description {
            if desc.chars().count() > MAX_NOTE_CHARS {
                return Err(ApiError::BadRequest(
                    "Backup contains a project description exceeding 4,000 characters.".into(),
                ));
            }
        }
        if !is_valid_hex_color(p.color.trim()) {
            return Err(ApiError::BadRequest(format!(
                "Backup project ('{}') has an invalid HEX color.",
                p.name
            )));
        }
        if let Some(s) = p.start_date {
            if !is_valid_planner_date(s) {
                return Err(ApiError::BadRequest(
                    "Backup project start date is outside 2026-12-01 ~ 2027-12-31.".into(),
                ));
            }
        }
        if let Some(t) = p.target_date {
            if !is_valid_planner_date(t) {
                return Err(ApiError::BadRequest(
                    "Backup project target date is outside 2026-12-01 ~ 2027-12-31.".into(),
                ));
            }
        }
        if let (Some(s), Some(t)) = (p.start_date, p.target_date) {
            if t < s {
                return Err(ApiError::BadRequest(format!(
                    "Backup project ('{}') target date is earlier than start date.",
                    p.name
                )));
            }
        }
        valid_project_ids.insert(p.id);
    }

    for plan in &payload.plans {
        let title = plan.title.trim();
        let cat = plan.category.trim();
        if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
            return Err(ApiError::BadRequest(
                "Backup contains an empty or >200-char task title.".into(),
            ));
        }
        if cat.is_empty() || cat.chars().count() > MAX_CATEGORY_CHARS {
            return Err(ApiError::BadRequest(
                "Backup contains an empty or >40-char category.".into(),
            ));
        }
        if let Some(ref note) = plan.note {
            if note.chars().count() > MAX_NOTE_CHARS {
                return Err(ApiError::BadRequest(
                    "Backup contains a task note exceeding 4,000 characters.".into(),
                ));
            }
        }
        if !is_valid_planner_date(plan.date) {
            return Err(ApiError::BadRequest(format!(
                "Backup contains a task date ({}) outside 2026-12-01 ~ 2027-12-31.",
                plan.date
            )));
        }
        if let Some(pid) = plan.project_id {
            if !valid_project_ids.contains(&pid) {
                return Err(ApiError::BadRequest(format!(
                    "Backup task ('{}') references unknown project ({}).",
                    plan.title, pid
                )));
            }
        }
    }

    for goal in &payload.goals {
        let title = goal.title.trim();
        if title.is_empty() || title.chars().count() > MAX_TITLE_CHARS {
            return Err(ApiError::BadRequest(
                "Backup contains an empty or >200-char goal title.".into(),
            ));
        }
        if let Some(ref note) = goal.note {
            if note.chars().count() > MAX_NOTE_CHARS {
                return Err(ApiError::BadRequest(
                    "Backup contains a goal note exceeding 4,000 characters.".into(),
                ));
            }
        }
        if goal.quarter > 4 || goal.progress > 100 {
            return Err(ApiError::BadRequest(
                "Backup contains an invalid quarter (0~4) or progress (0~100) goal.".into(),
            ));
        }
        if let Some(pid) = goal.project_id {
            if !valid_project_ids.contains(&pid) {
                return Err(ApiError::BadRequest(format!(
                    "Backup goal ('{}') references unknown project ({}).",
                    goal.title, pid
                )));
            }
        }
    }

    for msg in &payload.agent_messages {
        if !matches!(msg.role.as_str(), "user" | "assistant")
            || msg.content.chars().count() > 10_000
        {
            return Err(ApiError::BadRequest(
                "Backup contains an invalid agent message record.".into(),
            ));
        }
    }

    let result = db::import_workspace(&state.pool, &payload, replace_existing).await?;
    Ok(Json(result))
}
