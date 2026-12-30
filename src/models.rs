use chrono::NaiveDate;
use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

/// Distinguishes omitted JSON field (`None`) from explicit JSON `null` (`Some(None)`)
/// and explicit value (`Some(Some(v))`).
fn deserialize_nullable_field<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum GoalStatus {
    Planned,
    InProgress,
    Done,
}

impl GoalStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            GoalStatus::Planned => "Planned",
            GoalStatus::InProgress => "InProgress",
            GoalStatus::Done => "Done",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "InProgress" => GoalStatus::InProgress,
            "Done" => GoalStatus::Done,
            _ => GoalStatus::Planned,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProjectStatus {
    Planning,
    Active,
    OnHold,
    Completed,
}

impl ProjectStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProjectStatus::Planning => "Planning",
            ProjectStatus::Active => "Active",
            ProjectStatus::OnHold => "OnHold",
            ProjectStatus::Completed => "Completed",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Planning" => ProjectStatus::Planning,
            "OnHold" => ProjectStatus::OnHold,
            "Completed" => ProjectStatus::Completed,
            _ => ProjectStatus::Active,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Priority {
    Low,
    Medium,
    High,
}

impl Priority {
    pub fn as_str(&self) -> &'static str {
        match self {
            Priority::Low => "Low",
            Priority::Medium => "Medium",
            Priority::High => "High",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Low" => Priority::Low,
            "High" => Priority::High,
            _ => Priority::Medium,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum RepeatFrequency {
    #[default]
    None,
    Weekly,
    Biweekly,
    Monthly,
}

#[derive(Debug, Clone, Default)]
pub struct PlanFilter<'a> {
    pub date: Option<NaiveDate>,
    pub month: Option<u32>,
    pub category: Option<&'a str>,
    pub status: Option<&'a str>,
    pub project_id: Option<Uuid>,
    pub milestone_only: bool,
    pub search: Option<&'a str>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: Uuid,
    pub name: String,
    pub code: String,
    pub color: String,
    pub status: ProjectStatus,
    pub start_date: Option<NaiveDate>,
    pub target_date: Option<NaiveDate>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectOverview {
    #[serde(flatten)]
    pub project: Project,
    pub total_plans: i64,
    pub planned_count: i64,
    pub in_progress_count: i64,
    pub done_count: i64,
    pub milestone_count: i64,
    pub done_milestone_count: i64,
    pub completion_rate: u8,
    pub next_milestone: Option<PlanItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDetailResponse {
    pub overview: ProjectOverview,
    pub plans: Vec<PlanItem>,
    pub goals: Vec<AnnualGoal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanItem {
    pub id: Uuid,
    pub date: NaiveDate,
    pub title: String,
    pub category: String,
    pub status: GoalStatus,
    pub priority: Priority,
    pub is_milestone: bool,
    pub project_id: Option<Uuid>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnualGoal {
    pub id: Uuid,
    pub quarter: u8, // 0: annual/shared, 1..=4: Q1..Q4
    pub title: String,
    pub progress: u8, // 0..=100
    pub project_id: Option<Uuid>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Holiday {
    pub date: NaiveDate,
    pub name: String,
    pub is_substitute: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonthCalendarResponse {
    pub year: i32,
    pub month: u32,
    pub first_weekday: u32, // 0 (Sun) ~ 6 (Sat)
    pub days_in_month: u32,
    pub holidays: Vec<Holiday>,
    pub plans: Vec<PlanItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonthCount {
    pub month: u32,
    pub total: i64,
    pub done: i64,
    pub milestones: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct YearSummary {
    pub year: i32,
    pub total_projects: i64,
    pub active_projects: i64,
    pub completed_projects: i64,
    pub total_plans: i64,
    pub planned_count: i64,
    pub in_progress_count: i64,
    pub done_count: i64,
    pub total_milestones: i64,
    pub done_milestones: i64,
    pub total_goals: i64,
    pub avg_goal_progress: f64,
    pub dec_2026: MonthCount,
    pub monthly_counts: Vec<MonthCount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentChatRecord {
    pub id: Uuid,
    pub role: String,
    pub content: String,
    pub intent: Option<String>,
    pub cards_json: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceBackup {
    pub version: String,
    pub exported_at: String,
    pub projects: Vec<Project>,
    pub plans: Vec<PlanItem>,
    pub goals: Vec<AnnualGoal>,
    #[serde(default)]
    pub agent_messages: Vec<AgentChatRecord>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportResult {
    pub imported_projects: usize,
    pub imported_plans: usize,
    pub imported_goals: usize,
    pub imported_messages: usize,
}

#[derive(Debug, Default, Deserialize)]
pub struct ImportQuery {
    pub mode: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppConfigResponse {
    pub app_version: String,
    pub auth_enabled: bool,
    pub llm_mode: String,
}

#[derive(Debug, Deserialize)]
pub struct CalendarQuery {
    pub project_id: Option<Uuid>,
    pub milestone_only: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct IcsExportQuery {
    pub project_id: Option<Uuid>,
    pub include_holidays: Option<bool>,
    pub milestone_only: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CreateProjectRequest {
    pub name: String,
    pub code: String,
    pub color: Option<String>,
    pub status: Option<ProjectStatus>,
    pub start_date: Option<NaiveDate>,
    pub target_date: Option<NaiveDate>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProjectRequest {
    pub name: Option<String>,
    pub code: Option<String>,
    pub color: Option<String>,
    pub status: Option<ProjectStatus>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub start_date: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub target_date: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub description: Option<Option<String>>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePlanRequest {
    pub date: NaiveDate,
    pub title: String,
    pub category: String,
    #[serde(default)]
    pub status: Option<GoalStatus>,
    #[serde(default)]
    pub priority: Option<Priority>,
    #[serde(default)]
    pub is_milestone: bool,
    pub project_id: Option<Uuid>,
    pub note: Option<String>,
    #[serde(default)]
    pub repeat: RepeatFrequency,
    pub repeat_count: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePlanRequest {
    pub date: Option<NaiveDate>,
    pub title: Option<String>,
    pub category: Option<String>,
    pub status: Option<GoalStatus>,
    pub priority: Option<Priority>,
    pub is_milestone: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub project_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub note: Option<Option<String>>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePlanStatusRequest {
    pub status: GoalStatus,
}

#[derive(Debug, Deserialize)]
pub struct PlanQuery {
    pub date: Option<NaiveDate>,
    pub month: Option<u32>,
    pub category: Option<String>,
    pub status: Option<String>,
    pub project_id: Option<Uuid>,
    pub milestone_only: Option<bool>,
    pub q: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateGoalRequest {
    pub quarter: u8,
    pub title: String,
    #[serde(default)]
    pub progress: u8,
    pub project_id: Option<Uuid>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateGoalRequest {
    pub quarter: Option<u8>,
    pub title: Option<String>,
    pub progress: Option<u8>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub project_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub note: Option<Option<String>>,
}
