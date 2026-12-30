use crate::calendar::{max_planner_date, min_planner_date, HACKMAS_YEAR, TARGET_YEAR};
use crate::models::{
    AgentChatRecord, AnnualGoal, GoalStatus, ImportResult, MonthCount, PlanFilter, PlanItem,
    Priority, Project, ProjectOverview, ProjectStatus, WorkspaceBackup, YearSummary,
};
use chrono::{Duration, NaiveDate, Utc};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    Row, SqlitePool,
};
use std::{collections::HashMap, str::FromStr, time::Duration as StdDuration};
use uuid::Uuid;

pub async fn init_db(database_url: &str) -> Result<SqlitePool, sqlx::Error> {
    let is_memory = database_url.contains(":memory:");

    let mut options = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .foreign_keys(true)
        .busy_timeout(StdDuration::from_secs(5));

    if !is_memory {
        options = options
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal);
    }

    let max_conns = if is_memory { 1 } else { 8 };
    let pool = SqlitePoolOptions::new()
        .max_connections(max_conns)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    seed_initial_data(&pool).await?;

    Ok(pool)
}

pub async fn health_check(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1").execute(pool).await?;
    Ok(())
}

async fn seed_initial_data(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;

    let already_seeded: Option<(String,)> =
        sqlx::query_as("SELECT value FROM app_meta WHERE key = 'initial_seed_v1'")
            .fetch_optional(&mut *tx)
            .await?;

    if already_seeded.is_some() {
        return Ok(());
    }

    let (project_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM projects")
        .fetch_one(&mut *tx)
        .await?;
    let (plan_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM plans")
        .fetch_one(&mut *tx)
        .await?;
    let (goal_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM annual_goals")
        .fetch_one(&mut *tx)
        .await?;

    if project_count == 0 && plan_count == 0 && goal_count == 0 {
        let p_hack = Uuid::new_v4();
        let p_bsh = Uuid::new_v4();
        let p_blog = Uuid::new_v4();
        let p_saas = Uuid::new_v4();

        let seed_projects = [
            (
                p_hack,
                "hack-mas 2026 Sprint",
                "HACK",
                "#fbbf24",
                "Active",
                Some("2026-12-30"),
                Some("2026-12-31"),
                Some("Two-day holiday hackathon by jsmyn.labs on Devfolio — Code. Create. Celebrate."),
            ),
            (
                p_bsh,
                "Blue Santa hat 2027",
                "BSH",
                "#38bdf8",
                "Active",
                Some("2026-12-30"),
                Some("2027-03-31"),
                Some("Rust Axum + SQLite project, Kanban, and calendar studio with Blue Hat agent"),
            ),
            (
                p_blog,
                "Rust Systems Architecture Series",
                "RUST",
                "#818cf8",
                "Active",
                Some("2027-01-15"),
                Some("2027-06-30"),
                Some("Publish 12 practical Rust backend & SQLite engineering articles with benchmarks"),
            ),
            (
                p_saas,
                "Winter Productivity SaaS Beta",
                "SNOW",
                "#34d399",
                "Planning",
                Some("2027-04-01"),
                Some("2027-10-31"),
                Some("Team schedule sync, milestone alerts, and mobile PWA closed beta"),
            ),
        ];

        for (id, name, code, color, status, start_date, target_date, description) in seed_projects {
            sqlx::query(
                r#"
                INSERT INTO projects (id, name, code, color, status, start_date, target_date, description)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                "#,
            )
            .bind(id.to_string())
            .bind(name)
            .bind(code)
            .bind(color)
            .bind(status)
            .bind(start_date)
            .bind(target_date)
            .bind(description)
            .execute(&mut *tx)
            .await?;
        }

        let seed_goals = [
            (
                1_u8,
                "Ship Blue Santa hat for hack-mas & self-host v1.0",
                75_u8,
                Some(p_bsh),
                Some("Complete hack-mas Devfolio submission and polish 2027 workspace"),
            ),
            (
                2_u8,
                "Complete 12-part Rust & Web Backend Series",
                35_u8,
                Some(p_blog),
                Some("Publish biweekly deep dives with reproducible benchmarks"),
            ),
            (
                3_u8,
                "Onboard 50 beta users to Winter Productivity SaaS",
                15_u8,
                Some(p_saas),
                Some("Validate core calendar + Kanban workflows and collect feedback"),
            ),
            (
                4_u8,
                "2027 Retrospective & 2028 Roadmap Lock",
                0_u8,
                Some(p_hack),
                Some("Carry forward hackathon momentum into next year's milestones"),
            ),
            (
                0_u8,
                "Workout 3x/week & sustain healthy builder rhythm",
                30_u8,
                None,
                Some("Keep consistent energy throughout the year without burnout"),
            ),
        ];

        for (quarter, title, progress, project_id, note) in seed_goals {
            sqlx::query(
                "INSERT INTO annual_goals (id, quarter, title, progress, project_id, note) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(Uuid::new_v4().to_string())
            .bind(quarter as i64)
            .bind(title)
            .bind(progress as i64)
            .bind(project_id.map(|u| u.to_string()))
            .bind(note)
            .execute(&mut *tx)
            .await?;
        }

        let seed_plans = [
            (
                "2026-12-30",
                "hack-mas Day 1: Kickoff, Axum + SQLite Schema & UI Prototype",
                "Dev",
                "Done",
                "High",
                true,
                Some(p_hack),
                Some("jsmyn.labs hack-mas Dec 30 opening sprint"),
            ),
            (
                "2026-12-31",
                "hack-mas Day 2: Devfolio Submission & Live Demo Milestone",
                "Dev",
                "InProgress",
                "High",
                true,
                Some(p_hack),
                Some("Final polish, English UI, tests, and Devfolio submission"),
            ),
            (
                "2026-12-31",
                "New Year's Eve Builder Celebration & 2027 Goal Sync",
                "Personal",
                "Planned",
                "Medium",
                false,
                Some(p_hack),
                Some("Code. Create. Celebrate. Transition Dec 2026 sprint into 2027"),
            ),
            (
                "2027-01-04",
                "Finalize Axum + SQLite Project Domain Schema",
                "Dev",
                "Done",
                "High",
                true,
                Some(p_bsh),
                Some("Project-Task-Goal relational schema finalized"),
            ),
            (
                "2027-01-12",
                "Implement Kanban Board & Auto Progress Rollup",
                "Dev",
                "Done",
                "High",
                false,
                Some(p_bsh),
                Some("Automatically compute completion rate from finished tasks"),
            ),
            (
                "2027-01-20",
                "2027 Calendar Project Filtering & Milestone Highlights",
                "Dev",
                "InProgress",
                "High",
                false,
                Some(p_bsh),
                Some("Color badges and project deadline indicators"),
            ),
            (
                "2027-01-28",
                "Blue Santa hat MVP Internal Demo",
                "Dev",
                "Planned",
                "High",
                true,
                Some(p_bsh),
                Some("End-to-end project workflow review milestone"),
            ),
            (
                "2027-01-18",
                "Article 1 Draft: Axum Routers & Shared State Patterns",
                "Study",
                "InProgress",
                "Medium",
                false,
                Some(p_blog),
                Some("Compile benchmark tables and clean examples"),
            ),
            (
                "2027-02-02",
                "Article 2: Practical SQLite + sqlx Migrations",
                "Study",
                "Planned",
                "Medium",
                false,
                Some(p_blog),
                Some("Cover WAL mode and indexing strategies"),
            ),
            (
                "2027-02-07",
                "Lunar New Year Family Gathering & Rest",
                "Personal",
                "Planned",
                "Low",
                false,
                None,
                Some("Holiday recharge"),
            ),
            (
                "2027-03-26",
                "Blue Santa hat v1.0 Public Release",
                "Dev",
                "Planned",
                "High",
                true,
                Some(p_bsh),
                Some("Multi-stage Docker image packaging and deployment"),
            ),
            (
                "2027-04-05",
                "SaaS Requirements Spec & Wireframe Kickoff",
                "Design",
                "Planned",
                "High",
                true,
                Some(p_saas),
                Some("Define core user journeys and permission model"),
            ),
            (
                "2027-06-25",
                "Complete 12-Part Rust Series & Publish E-Book",
                "Study",
                "Planned",
                "High",
                true,
                Some(p_blog),
                Some("Publish first-half writing retrospective"),
            ),
            (
                "2027-09-20",
                "Winter Productivity SaaS Closed Beta Launch",
                "Work",
                "Planned",
                "High",
                true,
                Some(p_saas),
                Some("Invite early testers and open feedback channel"),
            ),
        ];

        for (date, title, category, status, priority, is_milestone, project_id, note) in seed_plans
        {
            sqlx::query(
                r#"
                INSERT INTO plans (id, date, title, category, status, priority, is_milestone, project_id, note)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                "#,
            )
            .bind(Uuid::new_v4().to_string())
            .bind(date)
            .bind(title)
            .bind(category)
            .bind(status)
            .bind(priority)
            .bind(if is_milestone { 1_i64 } else { 0_i64 })
            .bind(project_id.map(|u| u.to_string()))
            .bind(note)
            .execute(&mut *tx)
            .await?;
        }
    }

    sqlx::query("INSERT OR IGNORE INTO app_meta (key, value) VALUES ('initial_seed_v1', 'done')")
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(())
}

fn parse_opt_date(val: Option<String>) -> Result<Option<NaiveDate>, sqlx::Error> {
    match val {
        Some(s) if !s.trim().is_empty() => NaiveDate::parse_from_str(&s, "%Y-%m-%d")
            .map(Some)
            .map_err(|e| sqlx::Error::Decode(Box::new(e))),
        _ => Ok(None),
    }
}

fn parse_opt_uuid(val: Option<String>) -> Result<Option<Uuid>, sqlx::Error> {
    match val {
        Some(s) if !s.trim().is_empty() => Uuid::parse_str(&s)
            .map(Some)
            .map_err(|e| sqlx::Error::Decode(Box::new(e))),
        _ => Ok(None),
    }
}

fn row_to_project(row: &sqlx::sqlite::SqliteRow) -> Result<Project, sqlx::Error> {
    let id_str: String = row.try_get("id")?;
    let name: String = row.try_get("name")?;
    let code: String = row.try_get("code")?;
    let color: String = row.try_get("color")?;
    let status_str: String = row.try_get("status")?;
    let start_date_str: Option<String> = row.try_get("start_date")?;
    let target_date_str: Option<String> = row.try_get("target_date")?;
    let description: Option<String> = row.try_get("description")?;

    Ok(Project {
        id: Uuid::parse_str(&id_str).map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
        name,
        code,
        color,
        status: ProjectStatus::from_db_str(&status_str),
        start_date: parse_opt_date(start_date_str)?,
        target_date: parse_opt_date(target_date_str)?,
        description,
    })
}

fn row_to_plan(row: &sqlx::sqlite::SqliteRow) -> Result<PlanItem, sqlx::Error> {
    let id_str: String = row.try_get("id")?;
    let date_str: String = row.try_get("date")?;
    let title: String = row.try_get("title")?;
    let category: String = row.try_get("category")?;
    let status_str: String = row.try_get("status")?;
    let priority_str: String = row.try_get("priority")?;
    let is_milestone_int: i64 = row.try_get("is_milestone")?;
    let project_id_str: Option<String> = row.try_get("project_id")?;
    let note: Option<String> = row.try_get("note")?;

    let id = Uuid::parse_str(&id_str).map_err(|e| sqlx::Error::Decode(Box::new(e)))?;
    let date = NaiveDate::parse_from_str(&date_str, "%Y-%m-%d")
        .map_err(|e| sqlx::Error::Decode(Box::new(e)))?;

    Ok(PlanItem {
        id,
        date,
        title,
        category,
        status: GoalStatus::from_db_str(&status_str),
        priority: Priority::from_db_str(&priority_str),
        is_milestone: is_milestone_int != 0,
        project_id: parse_opt_uuid(project_id_str)?,
        note,
    })
}

fn row_to_goal(row: &sqlx::sqlite::SqliteRow) -> Result<AnnualGoal, sqlx::Error> {
    let id_str: String = row.try_get("id")?;
    let quarter: i64 = row.try_get("quarter")?;
    let title: String = row.try_get("title")?;
    let progress: i64 = row.try_get("progress")?;
    let project_id_str: Option<String> = row.try_get("project_id")?;
    let note: Option<String> = row.try_get("note")?;

    let id = Uuid::parse_str(&id_str).map_err(|e| sqlx::Error::Decode(Box::new(e)))?;

    Ok(AnnualGoal {
        id,
        quarter: quarter.clamp(0, 4) as u8,
        title,
        progress: progress.clamp(0, 100) as u8,
        project_id: parse_opt_uuid(project_id_str)?,
        note,
    })
}

/// Eliminate N+1 queries: single aggregate JOIN query + one incomplete-milestones query (fixed 2 queries total)
pub async fn list_projects_overview(
    pool: &SqlitePool,
) -> Result<Vec<ProjectOverview>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT
            p.id, p.name, p.code, p.color, p.status, p.start_date, p.target_date, p.description,
            COUNT(pl.id) AS total_plans,
            COALESCE(SUM(CASE WHEN pl.status = 'Planned' THEN 1 ELSE 0 END), 0) AS planned_count,
            COALESCE(SUM(CASE WHEN pl.status = 'InProgress' THEN 1 ELSE 0 END), 0) AS in_progress_count,
            COALESCE(SUM(CASE WHEN pl.status = 'Done' THEN 1 ELSE 0 END), 0) AS done_count,
            COALESCE(SUM(CASE WHEN pl.is_milestone = 1 THEN 1 ELSE 0 END), 0) AS milestone_count,
            COALESCE(SUM(CASE WHEN pl.is_milestone = 1 AND pl.status = 'Done' THEN 1 ELSE 0 END), 0) AS done_milestone_count
        FROM projects p
        LEFT JOIN plans pl ON pl.project_id = p.id
        GROUP BY p.id
        ORDER BY
            CASE p.status
                WHEN 'Active' THEN 1
                WHEN 'Planning' THEN 2
                WHEN 'OnHold' THEN 3
                WHEN 'Completed' THEN 4
                ELSE 5
            END,
            COALESCE(p.target_date, '9999-12-31') ASC,
            p.created_at ASC, p.rowid ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    let milestone_rows = sqlx::query(
        r#"
        SELECT id, date, title, category, status, priority, is_milestone, project_id, note
        FROM plans
        WHERE project_id IS NOT NULL AND is_milestone = 1 AND status != 'Done'
        ORDER BY date ASC, created_at ASC, rowid ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    let mut next_milestone_map: HashMap<Uuid, PlanItem> = HashMap::new();
    for mrow in milestone_rows {
        let plan = row_to_plan(&mrow)?;
        if let Some(pid) = plan.project_id {
            next_milestone_map.entry(pid).or_insert(plan);
        }
    }

    let mut result = Vec::with_capacity(rows.len());
    for row in rows {
        let project = row_to_project(&row)?;
        let total_plans: i64 = row.try_get("total_plans")?;
        let planned_count: i64 = row.try_get("planned_count")?;
        let in_progress_count: i64 = row.try_get("in_progress_count")?;
        let done_count: i64 = row.try_get("done_count")?;
        let milestone_count: i64 = row.try_get("milestone_count")?;
        let done_milestone_count: i64 = row.try_get("done_milestone_count")?;

        let completion_rate = if total_plans > 0 {
            ((done_count as f64 / total_plans as f64) * 100.0).round() as u8
        } else if project.status == ProjectStatus::Completed {
            100
        } else {
            0
        };

        let next_milestone = next_milestone_map.remove(&project.id);
        result.push(ProjectOverview {
            project,
            total_plans,
            planned_count,
            in_progress_count,
            done_count,
            milestone_count,
            done_milestone_count,
            completion_rate,
            next_milestone,
        });
    }

    Ok(result)
}

pub async fn build_project_overview(
    pool: &SqlitePool,
    project: Project,
) -> Result<ProjectOverview, sqlx::Error> {
    let pid = project.id.to_string();
    let (
        total_plans,
        planned_count,
        in_progress_count,
        done_count,
        milestone_count,
        done_milestone_count,
    ): (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*),
            COALESCE(SUM(CASE WHEN status = 'Planned' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN status = 'InProgress' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN status = 'Done' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN is_milestone = 1 THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN is_milestone = 1 AND status = 'Done' THEN 1 ELSE 0 END), 0)
        FROM plans
        WHERE project_id = ?1
        "#,
    )
    .bind(&pid)
    .fetch_one(pool)
    .await?;

    let next_milestone_row = sqlx::query(
        r#"
        SELECT id, date, title, category, status, priority, is_milestone, project_id, note
        FROM plans
        WHERE project_id = ?1 AND is_milestone = 1 AND status != 'Done'
        ORDER BY date ASC, created_at ASC, rowid ASC
        LIMIT 1
        "#,
    )
    .bind(&pid)
    .fetch_optional(pool)
    .await?;

    let next_milestone = next_milestone_row.as_ref().map(row_to_plan).transpose()?;

    let completion_rate = if total_plans > 0 {
        ((done_count as f64 / total_plans as f64) * 100.0).round() as u8
    } else if project.status == ProjectStatus::Completed {
        100
    } else {
        0
    };

    Ok(ProjectOverview {
        project,
        total_plans,
        planned_count,
        in_progress_count,
        done_count,
        milestone_count,
        done_milestone_count,
        completion_rate,
        next_milestone,
    })
}

pub async fn list_raw_projects(pool: &SqlitePool) -> Result<Vec<Project>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT id, name, code, color, status, start_date, target_date, description FROM projects ORDER BY created_at ASC, rowid ASC",
    )
    .fetch_all(pool)
    .await?;
    rows.iter().map(row_to_project).collect()
}

pub async fn get_project(pool: &SqlitePool, id: Uuid) -> Result<Option<Project>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT id, name, code, color, status, start_date, target_date, description FROM projects WHERE id = ?1",
    )
    .bind(id.to_string())
    .fetch_optional(pool)
    .await?;

    row.as_ref().map(row_to_project).transpose()
}

pub async fn create_project(pool: &SqlitePool, project: &Project) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO projects (id, name, code, color, status, start_date, target_date, description)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
        "#,
    )
    .bind(project.id.to_string())
    .bind(&project.name)
    .bind(&project.code)
    .bind(&project.color)
    .bind(project.status.as_str())
    .bind(project.start_date.map(|d| d.format("%Y-%m-%d").to_string()))
    .bind(project.target_date.map(|d| d.format("%Y-%m-%d").to_string()))
    .bind(&project.description)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn update_project(pool: &SqlitePool, project: &Project) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        r#"
        UPDATE projects
        SET name = ?1, code = ?2, color = ?3, status = ?4, start_date = ?5, target_date = ?6, description = ?7
        WHERE id = ?8
        "#,
    )
    .bind(&project.name)
    .bind(&project.code)
    .bind(&project.color)
    .bind(project.status.as_str())
    .bind(project.start_date.map(|d| d.format("%Y-%m-%d").to_string()))
    .bind(project.target_date.map(|d| d.format("%Y-%m-%d").to_string()))
    .bind(&project.description)
    .bind(project.id.to_string())
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}

pub async fn delete_project(pool: &SqlitePool, id: Uuid) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM projects WHERE id = ?1")
        .bind(id.to_string())
        .execute(pool)
        .await?;

    Ok(result.rows_affected() > 0)
}

pub async fn list_plans_for_month(
    pool: &SqlitePool,
    year: i32,
    month: u32,
    project_id: Option<Uuid>,
    milestone_only: bool,
) -> Result<Vec<PlanItem>, sqlx::Error> {
    let mut sql = String::from(
        "SELECT id, date, title, category, status, priority, is_milestone, project_id, note FROM plans WHERE date LIKE ?",
    );
    let mut binds = vec![format!("{:04}-{:02}-%", year, month)];

    if let Some(pid) = project_id {
        sql.push_str(" AND project_id = ?");
        binds.push(pid.to_string());
    }
    if milestone_only {
        sql.push_str(" AND is_milestone = 1");
    }

    sql.push_str(" ORDER BY date ASC, is_milestone DESC, created_at ASC, rowid ASC");

    let mut query = sqlx::query(&sql);
    for b in binds {
        query = query.bind(b);
    }

    let rows = query.fetch_all(pool).await?;
    rows.iter().map(row_to_plan).collect()
}

pub async fn list_plans(
    pool: &SqlitePool,
    filter: &PlanFilter<'_>,
) -> Result<Vec<PlanItem>, sqlx::Error> {
    let mut sql = String::from(
        "SELECT id, date, title, category, status, priority, is_milestone, project_id, note FROM plans WHERE 1=1",
    );
    let mut binds: Vec<String> = Vec::new();

    if let Some(d) = filter.date {
        sql.push_str(" AND date = ?");
        binds.push(d.format("%Y-%m-%d").to_string());
    } else if let Some(m) = filter.month {
        sql.push_str(" AND date LIKE ?");
        binds.push(format!("{:04}-{:02}-%", TARGET_YEAR, m));
    }

    if let Some(cat) = filter.category {
        if !cat.trim().is_empty() && cat != "ALL" {
            sql.push_str(" AND category = ?");
            binds.push(cat.trim().to_string());
        }
    }

    if let Some(st) = filter.status {
        if !st.trim().is_empty() && st != "ALL" {
            sql.push_str(" AND status = ?");
            binds.push(st.trim().to_string());
        }
    }

    if let Some(pid) = filter.project_id {
        sql.push_str(" AND project_id = ?");
        binds.push(pid.to_string());
    }

    if filter.milestone_only {
        sql.push_str(" AND is_milestone = 1");
    }

    let search_needle = filter
        .search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);

    if let Some(ref needle) = search_needle {
        // Pure-ASCII needles can also pre-filter at the SQLite layer; non-ASCII needles
        // MUST use Rust's full Unicode case-folding so characters like 'İ'/'Ü' match accurately.
        if needle.is_ascii() {
            sql.push_str(
                r" AND (LOWER(title) LIKE ? ESCAPE '\' OR LOWER(COALESCE(note, '')) LIKE ? ESCAPE '\')",
            );
            let escaped = needle
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            let pat = format!("%{}%", escaped);
            binds.push(pat.clone());
            binds.push(pat);
        }
    }

    sql.push_str(" ORDER BY date ASC, is_milestone DESC, created_at ASC, rowid ASC");

    let mut query = sqlx::query(&sql);
    for b in binds {
        query = query.bind(b);
    }

    let rows = query.fetch_all(pool).await?;
    let mut items: Vec<PlanItem> = Vec::with_capacity(rows.len());
    for row in &rows {
        let item = row_to_plan(row)?;
        if let Some(ref needle) = search_needle {
            let title_match = item.title.to_lowercase().contains(needle);
            let note_match = item
                .note
                .as_deref()
                .map(|n| n.to_lowercase().contains(needle))
                .unwrap_or(false);
            if !title_match && !note_match {
                continue;
            }
        }
        items.push(item);
    }
    Ok(items)
}

pub async fn get_plan(pool: &SqlitePool, id: Uuid) -> Result<Option<PlanItem>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT id, date, title, category, status, priority, is_milestone, project_id, note FROM plans WHERE id = ?1",
    )
    .bind(id.to_string())
    .fetch_optional(pool)
    .await?;

    row.as_ref().map(row_to_plan).transpose()
}

pub async fn create_plan(pool: &SqlitePool, item: &PlanItem) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO plans (id, date, title, category, status, priority, is_milestone, project_id, note)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
        "#,
    )
    .bind(item.id.to_string())
    .bind(item.date.format("%Y-%m-%d").to_string())
    .bind(&item.title)
    .bind(&item.category)
    .bind(item.status.as_str())
    .bind(item.priority.as_str())
    .bind(if item.is_milestone { 1_i64 } else { 0_i64 })
    .bind(item.project_id.map(|u| u.to_string()))
    .bind(&item.note)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn create_plans_batch(pool: &SqlitePool, items: &[PlanItem]) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    for item in items {
        sqlx::query(
            r#"
            INSERT INTO plans (id, date, title, category, status, priority, is_milestone, project_id, note)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            "#,
        )
        .bind(item.id.to_string())
        .bind(item.date.format("%Y-%m-%d").to_string())
        .bind(&item.title)
        .bind(&item.category)
        .bind(item.status.as_str())
        .bind(item.priority.as_str())
        .bind(if item.is_milestone { 1_i64 } else { 0_i64 })
        .bind(item.project_id.map(|u| u.to_string()))
        .bind(&item.note)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn update_plan(pool: &SqlitePool, item: &PlanItem) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        r#"
        UPDATE plans
        SET date = ?1, title = ?2, category = ?3, status = ?4, priority = ?5, is_milestone = ?6, project_id = ?7, note = ?8
        WHERE id = ?9
        "#,
    )
    .bind(item.date.format("%Y-%m-%d").to_string())
    .bind(&item.title)
    .bind(&item.category)
    .bind(item.status.as_str())
    .bind(item.priority.as_str())
    .bind(if item.is_milestone { 1_i64 } else { 0_i64 })
    .bind(item.project_id.map(|u| u.to_string()))
    .bind(&item.note)
    .bind(item.id.to_string())
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}

#[derive(Debug, Clone)]
pub struct BatchShiftOutcome {
    pub updated: Vec<PlanItem>,
    pub actually_moved: usize,
    pub clamped_at_boundary: usize,
}

/// Batch-shift dates for matching plans (single query + transactional guarantee, clamped to 2027)
pub async fn shift_plans_dates(
    pool: &SqlitePool,
    plan_ids: &[Uuid],
    delta_days: i64,
) -> Result<BatchShiftOutcome, sqlx::Error> {
    if plan_ids.is_empty() {
        return Ok(BatchShiftOutcome {
            updated: Vec::new(),
            actually_moved: 0,
            clamped_at_boundary: 0,
        });
    }

    let min_date = min_planner_date();
    let max_date = max_planner_date();
    let mut updated = Vec::with_capacity(plan_ids.len());
    let mut actually_moved = 0usize;
    let mut clamped_at_boundary = 0usize;
    let mut tx = pool.begin().await?;

    let placeholders = std::iter::repeat_n("?", plan_ids.len())
        .collect::<Vec<_>>()
        .join(", ");
    let select_sql = format!(
        "SELECT id, date, title, category, status, priority, is_milestone, project_id, note FROM plans WHERE id IN ({placeholders}) ORDER BY date ASC, created_at ASC, rowid ASC"
    );
    let mut select_q = sqlx::query(&select_sql);
    for id in plan_ids {
        select_q = select_q.bind(id.to_string());
    }
    let rows = select_q.fetch_all(&mut *tx).await?;

    for r in rows {
        let mut plan = row_to_plan(&r)?;
        let old_date = plan.date;
        let unclamped = old_date + Duration::days(delta_days);
        let new_date = unclamped.clamp(min_date, max_date);
        if new_date != unclamped {
            clamped_at_boundary += 1;
        }
        if new_date != old_date {
            actually_moved += 1;
            sqlx::query("UPDATE plans SET date = ?1 WHERE id = ?2")
                .bind(new_date.format("%Y-%m-%d").to_string())
                .bind(plan.id.to_string())
                .execute(&mut *tx)
                .await?;
        }
        plan.date = new_date;
        updated.push(plan);
    }

    tx.commit().await?;
    Ok(BatchShiftOutcome {
        updated,
        actually_moved,
        clamped_at_boundary,
    })
}

pub async fn delete_plan(pool: &SqlitePool, id: Uuid) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM plans WHERE id = ?1")
        .bind(id.to_string())
        .execute(pool)
        .await?;

    Ok(result.rows_affected() > 0)
}

pub async fn list_goals(
    pool: &SqlitePool,
    project_id: Option<Uuid>,
) -> Result<Vec<AnnualGoal>, sqlx::Error> {
    let rows = if let Some(pid) = project_id {
        sqlx::query(
            "SELECT id, quarter, title, progress, project_id, note FROM annual_goals WHERE project_id = ?1 ORDER BY quarter ASC, created_at ASC, rowid ASC",
        )
        .bind(pid.to_string())
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query(
            "SELECT id, quarter, title, progress, project_id, note FROM annual_goals ORDER BY quarter ASC, created_at ASC, rowid ASC",
        )
        .fetch_all(pool)
        .await?
    };

    rows.iter().map(row_to_goal).collect()
}

pub async fn get_goal(pool: &SqlitePool, id: Uuid) -> Result<Option<AnnualGoal>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT id, quarter, title, progress, project_id, note FROM annual_goals WHERE id = ?1",
    )
    .bind(id.to_string())
    .fetch_optional(pool)
    .await?;

    row.as_ref().map(row_to_goal).transpose()
}

pub async fn create_goal(pool: &SqlitePool, goal: &AnnualGoal) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO annual_goals (id, quarter, title, progress, project_id, note) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(goal.id.to_string())
    .bind(goal.quarter as i64)
    .bind(&goal.title)
    .bind(goal.progress as i64)
    .bind(goal.project_id.map(|u| u.to_string()))
    .bind(&goal.note)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn update_goal(pool: &SqlitePool, goal: &AnnualGoal) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE annual_goals SET quarter = ?1, title = ?2, progress = ?3, project_id = ?4, note = ?5 WHERE id = ?6",
    )
    .bind(goal.quarter as i64)
    .bind(&goal.title)
    .bind(goal.progress as i64)
    .bind(goal.project_id.map(|u| u.to_string()))
    .bind(&goal.note)
    .bind(goal.id.to_string())
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}

pub async fn delete_goal(pool: &SqlitePool, id: Uuid) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM annual_goals WHERE id = ?1")
        .bind(id.to_string())
        .execute(pool)
        .await?;

    Ok(result.rows_affected() > 0)
}

pub async fn get_year_summary(pool: &SqlitePool) -> Result<YearSummary, sqlx::Error> {
    let year_prefix = format!("{:04}-%", TARGET_YEAR);
    let dec26_prefix = format!("{:04}-12-%", HACKMAS_YEAR);

    let (total_projects, active_projects, completed_projects): (i64, i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*),
            COALESCE(SUM(CASE WHEN status = 'Active' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN status = 'Completed' THEN 1 ELSE 0 END), 0)
        FROM projects
        "#,
    )
    .fetch_one(pool)
    .await?;

    let (
        total_plans,
        planned_count,
        in_progress_count,
        done_count,
        total_milestones,
        done_milestones,
    ): (i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*) AS total,
            COALESCE(SUM(CASE WHEN status = 'Planned' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN status = 'InProgress' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN status = 'Done' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN is_milestone = 1 THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN is_milestone = 1 AND status = 'Done' THEN 1 ELSE 0 END), 0)
        FROM plans
        WHERE date LIKE ?1 OR date LIKE ?2
        "#,
    )
    .bind(&year_prefix)
    .bind(&dec26_prefix)
    .fetch_one(pool)
    .await?;

    let (dec26_total, dec26_done, dec26_milestones): (i64, i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*),
            COALESCE(SUM(CASE WHEN status = 'Done' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN is_milestone = 1 THEN 1 ELSE 0 END), 0)
        FROM plans
        WHERE date LIKE ?1
        "#,
    )
    .bind(&dec26_prefix)
    .fetch_one(pool)
    .await?;

    let dec_2026 = MonthCount {
        month: 12,
        total: dec26_total,
        done: dec26_done,
        milestones: dec26_milestones,
    };

    let (total_goals, avg_goal_progress): (i64, f64) = sqlx::query_as(
        "SELECT COUNT(*), COALESCE(AVG(CAST(progress AS REAL)), 0.0) FROM annual_goals",
    )
    .fetch_one(pool)
    .await?;

    let month_rows = sqlx::query(
        r#"
        SELECT
            CAST(substr(date, 6, 2) AS INTEGER) AS m,
            COUNT(*) AS total,
            COALESCE(SUM(CASE WHEN status = 'Done' THEN 1 ELSE 0 END), 0) AS done,
            COALESCE(SUM(CASE WHEN is_milestone = 1 THEN 1 ELSE 0 END), 0) AS milestones
        FROM plans
        WHERE date LIKE ?1
        GROUP BY m
        "#,
    )
    .bind(&year_prefix)
    .fetch_all(pool)
    .await?;

    let mut monthly_counts: Vec<MonthCount> = (1..=12)
        .map(|month| MonthCount {
            month,
            total: 0,
            done: 0,
            milestones: 0,
        })
        .collect();

    for row in month_rows {
        let m: i64 = row.try_get("m")?;
        let total: i64 = row.try_get("total")?;
        let done: i64 = row.try_get("done")?;
        let milestones: i64 = row.try_get("milestones")?;
        if (1..=12).contains(&m) {
            let idx = (m - 1) as usize;
            monthly_counts[idx].total = total;
            monthly_counts[idx].done = done;
            monthly_counts[idx].milestones = milestones;
        }
    }

    Ok(YearSummary {
        year: TARGET_YEAR,
        total_projects,
        active_projects,
        completed_projects,
        total_plans,
        planned_count,
        in_progress_count,
        done_count,
        total_milestones,
        done_milestones,
        total_goals,
        avg_goal_progress: (avg_goal_progress * 10.0).round() / 10.0,
        dec_2026,
        monthly_counts,
    })
}

/* ==================== AGENT CHAT HISTORY ==================== */

pub async fn append_agent_turn(
    pool: &SqlitePool,
    user_prompt: &str,
    assistant_reply: &str,
    intent: Option<&str>,
    cards_json: Option<&str>,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    let ts = Utc::now().to_rfc3339();
    let user_ts = ts.clone();
    let assistant_ts = ts;

    sqlx::query(
        "INSERT INTO agent_messages (id, role, content, intent, cards_json, created_at) VALUES (?1, 'user', ?2, NULL, NULL, ?3)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(user_prompt)
    .bind(&user_ts)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO agent_messages (id, role, content, intent, cards_json, created_at) VALUES (?1, 'assistant', ?2, ?3, ?4, ?5)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(assistant_reply)
    .bind(intent)
    .bind(cards_json)
    .bind(&assistant_ts)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(())
}

pub async fn list_agent_messages(
    pool: &SqlitePool,
    limit: i64,
) -> Result<Vec<AgentChatRecord>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, role, content, intent, cards_json, created_at
        FROM (
            SELECT rowid AS rid, id, role, content, intent, cards_json, created_at
            FROM agent_messages
            ORDER BY created_at DESC, rowid DESC
            LIMIT ?1
        )
        ORDER BY created_at ASC, rid ASC
        "#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let id_str: String = row.try_get("id")?;
        out.push(AgentChatRecord {
            id: Uuid::parse_str(&id_str).map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            role: row.try_get("role")?,
            content: row.try_get("content")?,
            intent: row.try_get("intent")?,
            cards_json: row.try_get("cards_json")?,
            created_at: row.try_get("created_at")?,
        });
    }
    Ok(out)
}

pub async fn clear_agent_messages(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM agent_messages").execute(pool).await?;
    Ok(())
}

/* ==================== WORKSPACE BACKUP & RESTORE ==================== */

pub async fn export_workspace(pool: &SqlitePool) -> Result<WorkspaceBackup, sqlx::Error> {
    let projects = list_raw_projects(pool).await?;
    let plans = list_plans(pool, &PlanFilter::default()).await?;
    let goals = list_goals(pool, None).await?;
    let agent_messages = list_agent_messages(pool, 500).await?;

    Ok(WorkspaceBackup {
        version: env!("CARGO_PKG_VERSION").to_string(),
        exported_at: Utc::now().to_rfc3339(),
        projects,
        plans,
        goals,
        agent_messages,
    })
}

pub async fn import_workspace(
    pool: &SqlitePool,
    backup: &WorkspaceBackup,
    replace_existing: bool,
) -> Result<ImportResult, sqlx::Error> {
    let mut tx = pool.begin().await?;

    if replace_existing {
        sqlx::query("DELETE FROM annual_goals")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM plans").execute(&mut *tx).await?;
        sqlx::query("DELETE FROM projects")
            .execute(&mut *tx)
            .await?;
        if !backup.agent_messages.is_empty() {
            sqlx::query("DELETE FROM agent_messages")
                .execute(&mut *tx)
                .await?;
        }
    }

    for p in &backup.projects {
        sqlx::query(
            r#"
            INSERT INTO projects (id, name, code, color, status, start_date, target_date, description)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                code = excluded.code,
                color = excluded.color,
                status = excluded.status,
                start_date = excluded.start_date,
                target_date = excluded.target_date,
                description = excluded.description
            "#,
        )
        .bind(p.id.to_string())
        .bind(&p.name)
        .bind(&p.code)
        .bind(&p.color)
        .bind(p.status.as_str())
        .bind(p.start_date.map(|d| d.format("%Y-%m-%d").to_string()))
        .bind(p.target_date.map(|d| d.format("%Y-%m-%d").to_string()))
        .bind(&p.description)
        .execute(&mut *tx)
        .await?;
    }

    for item in &backup.plans {
        sqlx::query(
            r#"
            INSERT INTO plans (id, date, title, category, status, priority, is_milestone, project_id, note)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            ON CONFLICT(id) DO UPDATE SET
                date = excluded.date,
                title = excluded.title,
                category = excluded.category,
                status = excluded.status,
                priority = excluded.priority,
                is_milestone = excluded.is_milestone,
                project_id = excluded.project_id,
                note = excluded.note
            "#,
        )
        .bind(item.id.to_string())
        .bind(item.date.format("%Y-%m-%d").to_string())
        .bind(&item.title)
        .bind(&item.category)
        .bind(item.status.as_str())
        .bind(item.priority.as_str())
        .bind(if item.is_milestone { 1_i64 } else { 0_i64 })
        .bind(item.project_id.map(|u| u.to_string()))
        .bind(&item.note)
        .execute(&mut *tx)
        .await?;
    }

    for g in &backup.goals {
        sqlx::query(
            r#"
            INSERT INTO annual_goals (id, quarter, title, progress, project_id, note)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(id) DO UPDATE SET
                quarter = excluded.quarter,
                title = excluded.title,
                progress = excluded.progress,
                project_id = excluded.project_id,
                note = excluded.note
            "#,
        )
        .bind(g.id.to_string())
        .bind(g.quarter as i64)
        .bind(&g.title)
        .bind(g.progress as i64)
        .bind(g.project_id.map(|u| u.to_string()))
        .bind(&g.note)
        .execute(&mut *tx)
        .await?;
    }

    for msg in &backup.agent_messages {
        sqlx::query(
            r#"
            INSERT INTO agent_messages (id, role, content, intent, cards_json, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(id) DO UPDATE SET
                role = excluded.role,
                content = excluded.content,
                intent = excluded.intent,
                cards_json = excluded.cards_json,
                created_at = excluded.created_at
            "#,
        )
        .bind(msg.id.to_string())
        .bind(&msg.role)
        .bind(&msg.content)
        .bind(&msg.intent)
        .bind(&msg.cards_json)
        .bind(&msg.created_at)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;

    Ok(ImportResult {
        imported_projects: backup.projects.len(),
        imported_plans: backup.plans.len(),
        imported_goals: backup.goals.len(),
        imported_messages: backup.agent_messages.len(),
    })
}
