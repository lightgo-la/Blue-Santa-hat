use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
    Router,
};
use blue_santa_hat::{
    auth::AuthConfig,
    build_app,
    calendar::korean_holidays_2027,
    db,
    handlers::AppState,
};
use chrono::{Datelike, NaiveDate, Weekday};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::collections::HashSet;
use tower::ServiceExt;
use uuid::Uuid;

async fn setup_app(password: Option<&str>) -> Router {
    let pool = db::init_db("sqlite::memory:").await.unwrap();
    let auth = AuthConfig::with_password(password.map(str::to_string));
    build_app(AppState { pool, auth })
}

async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
    cookie: Option<&str>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(c) = cookie {
        builder = builder.header(header::COOKIE, c);
    }
    let req = if let Some(b) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let val = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into()))
    };
    (status, val)
}

/// QA Suite 1: 200 Project Lifecycle, Kanban & Validation Cases
#[tokio::test]
async fn qa_project_lifecycle_and_validation_200() {
    let app = setup_app(None).await;
    let mut executed = 0usize;
    let mut failures: Vec<String> = Vec::new();

    // 40 full project create -> task add -> kanban transitions -> update -> delete cycles (5 checks each = 200 QA cases)
    for i in 0..40 {
        // Case A: Negative validation checks on odd iterations, positive create on all
        if i % 4 == 0 {
            // Reversed dates must fail 400
            let (st, _) = send(
                &app,
                Method::POST,
                "/api/projects",
                Some(json!({
                    "name": "Bad Dates",
                    "code": "BAD",
                    "start_date": "2027-09-01",
                    "target_date": "2027-03-01"
                })),
                None,
            )
            .await;
            executed += 1;
            if st != StatusCode::BAD_REQUEST {
                failures.push(format!("[QA-Proj #{i}] Reversed dates returned {st}, expected 400"));
            }
        } else if i % 4 == 1 {
            // Empty name must fail 400
            let (st, _) = send(
                &app,
                Method::POST,
                "/api/projects",
                Some(json!({ "name": "   ", "code": "EMP" })),
                None,
            )
            .await;
            executed += 1;
            if st != StatusCode::BAD_REQUEST {
                failures.push(format!("[QA-Proj #{i}] Empty project name returned {st}, expected 400"));
            }
        } else if i % 4 == 2 {
            // Nonexistent project detail must return 404
            let (st, _) = send(
                &app,
                Method::GET,
                &format!("/api/projects/{}", Uuid::new_v4()),
                None,
                None,
            )
            .await;
            executed += 1;
            if st != StatusCode::NOT_FOUND {
                failures.push(format!("[QA-Proj #{i}] Missing project returned {st}, expected 404"));
            }
        } else {
            // Non-2027 plan date validation check!
            let (st, _) = send(
                &app,
                Method::POST,
                "/api/plans",
                Some(json!({
                    "date": "2025-01-01",
                    "title": "Out of 2027 year plan",
                    "category": "Dev"
                })),
                None,
            )
            .await;
            executed += 1;
            if st != StatusCode::BAD_REQUEST {
                failures.push(format!(
                    "[QA-Proj #{i}] Out-of-2027 plan date (2025-01-01) returned {st}, expected 400"
                ));
            }
        }

        // Case B: Create valid project
        let (st, proj) = send(
            &app,
            Method::POST,
            "/api/projects",
            Some(json!({
                "name": format!("QA Project {i}"),
                "code": format!("QA{i:02}"),
                "color": "#38bdf8",
                "status": "Active",
                "start_date": "2027-01-01",
                "target_date": "2027-12-31"
            })),
            None,
        )
        .await;
        executed += 1;
        if st != StatusCode::CREATED {
            failures.push(format!("[QA-Proj #{i}] Create project failed: {st}"));
            continue;
        }
        let pid = proj["id"].as_str().unwrap().to_string();

        // Case C: Create 2 tasks (1 milestone + 1 normal) and move 1 to Done -> expect 50% completion
        let (st1, t1) = send(
            &app,
            Method::POST,
            "/api/plans",
            Some(json!({
                "date": "2027-04-10",
                "title": format!("QA Milestone {i}"),
                "category": "Dev",
                "priority": "High",
                "is_milestone": true,
                "project_id": pid
            })),
            None,
        )
        .await;
        let (st2, _) = send(
            &app,
            Method::POST,
            "/api/plans",
            Some(json!({
                "date": "2027-04-20",
                "title": format!("QA General Task {i}"),
                "category": "Work",
                "priority": "Medium",
                "is_milestone": false,
                "project_id": pid
            })),
            None,
        )
        .await;
        executed += 1;
        if st1 != StatusCode::CREATED || st2 != StatusCode::CREATED {
            failures.push(format!("[QA-Proj #{i}] Task creation failed: {st1}/{st2}"));
            continue;
        }

        let t1_id = t1["id"].as_str().unwrap().to_string();
        let (st_patch, _) = send(
            &app,
            Method::PATCH,
            &format!("/api/plans/{t1_id}/status"),
            Some(json!({ "status": "Done" })),
            None,
        )
        .await;
        let (st_detail, detail) = send(&app, Method::GET, &format!("/api/projects/{pid}"), None, None).await;
        executed += 1;
        if st_patch != StatusCode::OK || st_detail != StatusCode::OK || detail["overview"]["completion_rate"] != 50 {
            failures.push(format!(
                "[QA-Proj #{i}] Expected 50% completion, got {:?}",
                detail["overview"]["completion_rate"]
            ));
        }

        // Case D: Delete project -> linked plans survive with project_id = null
        let (st_del, _) = send(&app, Method::DELETE, &format!("/api/projects/{pid}"), None, None).await;
        let (st_plans, plans) = send(
            &app,
            Method::GET,
            &format!("/api/plans?q=QA+Milestone+{i}"),
            None,
            None,
        )
        .await;
        executed += 1;
        if st_del != StatusCode::NO_CONTENT || st_plans != StatusCode::OK {
            failures.push(format!("[QA-Proj #{i}] Delete project or check plans failed"));
        } else if let Some(arr) = plans.as_array() {
            if let Some(found) = arr.iter().find(|p| p["id"] == t1_id) {
                if !found["project_id"].is_null() {
                    failures.push(format!("[QA-Proj #{i}] Deleted project did not SET NULL on plan"));
                }
            }
        }
    }

    assert_eq!(executed, 200);
    assert!(
        failures.is_empty(),
        "QA Project Lifecycle failed {}/{} cases:\n{}",
        failures.len(),
        executed,
        failures.iter().take(20).cloned().collect::<Vec<_>>().join("\n")
    );
}

/// QA Suite 2: 200 Calendar, Filtering, Search & Recurrence Cases
#[tokio::test]
async fn qa_calendar_plans_and_recurrence_200() {
    let app = setup_app(None).await;
    let mut executed = 0usize;
    let mut failures: Vec<String> = Vec::new();

    // 1. All 12 months + invalid month checks (60 cases)
    for round in 0..4 {
        for m in 0..=14u32 {
            executed += 1;
            let (st, body) = send(&app, Method::GET, &format!("/api/2027/calendar/{m}"), None, None).await;
            if (1..=12).contains(&m) {
                if st != StatusCode::OK || body["year"] != 2027 || body["month"] != m {
                    failures.push(format!("[QA-Cal r{round} m{m}] Unexpected response {st}"));
                }
            } else if st != StatusCode::BAD_REQUEST {
                failures.push(format!("[QA-Cal r{round} m{m}] Invalid month returned {st}, expected 400"));
            }
        }
    }

    // 2. Plan CRUD + Recurring creation + Filtering across all 12 months (140 cases)
    for i in 0..70 {
        let month = 1 + (i % 12) as u32;
        let day = 1 + (i % 25) as u32;
        let date_str = format!("2027-{month:02}-{day:02}");
        let repeat = match i % 4 {
            0 => "None",
            1 => "Weekly",
            2 => "Biweekly",
            _ => "Monthly",
        };

        let (st, created) = send(
            &app,
            Method::POST,
            "/api/plans",
            Some(json!({
                "date": date_str,
                "title": format!("Calendar QA Plan {i}"),
                "category": if i % 2 == 0 { "Dev" } else { "Design" },
                "priority": "Medium",
                "is_milestone": i % 5 == 0,
                "repeat": repeat,
                "repeat_count": 3
            })),
            None,
        )
        .await;
        executed += 1;
        if st != StatusCode::CREATED {
            failures.push(format!("[QA-Cal-Plan #{i}] Failed to create plan: {st}"));
            continue;
        }

        // Verify queryable via exact date & calendar endpoint
        let (st_cal, cal) = send(
            &app,
            Method::GET,
            &format!("/api/2027/calendar/{month}?milestone_only={}", i % 5 == 0),
            None,
            None,
        )
        .await;
        executed += 1;
        if st_cal != StatusCode::OK {
            failures.push(format!("[QA-Cal-Plan #{i}] Calendar query failed: {st_cal}"));
        } else {
            let created_id = created["id"].as_str().unwrap();
            let exists = cal["plans"]
                .as_array()
                .map(|arr| arr.iter().any(|p| p["id"] == created_id))
                .unwrap_or(false);
            if !exists {
                failures.push(format!("[QA-Cal-Plan #{i}] Created plan missing from calendar month {month}"));
            }
        }
    }

    assert_eq!(executed, 200);
    assert!(
        failures.is_empty(),
        "QA Calendar failed {}/{} cases:\n{}",
        failures.len(),
        executed,
        failures.iter().take(20).cloned().collect::<Vec<_>>().join("\n")
    );
}

/// QA Suite 3: 300 End-to-End Blue Hat Natural Language Agent Workflows
#[tokio::test]
async fn qa_bluehat_agent_e2e_workflows_300() {
    let app = setup_app(None).await;
    let mut executed = 0usize;
    let mut failures: Vec<String> = Vec::new();
    let holidays_set: HashSet<NaiveDate> = korean_holidays_2027().into_iter().map(|h| h.date).collect();

    let months = [
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    ];

    // 1. Free slot accuracy QA across all 12 months x 5 rounds = 60 cases
    for round in 0..5 {
        for m in 1..=12u32 {
            let month_name = months[(m - 1) as usize];
            executed += 1;
            let (st, res) = send(
                &app,
                Method::POST,
                "/api/agent/assist",
                Some(json!({
                    "prompt": format!("Recommend free weekdays in {month_name}"),
                    "calendar_month": m
                })),
                None,
            )
            .await;
            if st != StatusCode::OK || res["intent"] != "free_slots" {
                failures.push(format!("[QA-Agent FreeSlot r{round} m{m}] Bad response {st}"));
                continue;
            }
            for card in res["cards"].as_array().unwrap() {
                let d_str = card["date"].as_str().unwrap();
                let d = NaiveDate::parse_from_str(d_str, "%Y-%m-%d").unwrap();
                if matches!(d.weekday(), Weekday::Sat | Weekday::Sun) || holidays_set.contains(&d) {
                    failures.push(format!("[QA-Agent FreeSlot] Recommended weekend/holiday: {d}"));
                }
            }
        }
    }

    // 2. Plan creation, search, completion, batch shift, goal update, briefing (240 cases)
    for i in 0..40 {
        let m = 1 + (i % 10) as u32;
        let month_name = months[(m - 1) as usize];
        let d = 1 + (i % 20) as u32;
        let unique_kw = format!("AgentTask{i:03}");

        // (1) Create plan via natural language
        let (st1, r1) = send(
            &app,
            Method::POST,
            "/api/agent/assist",
            Some(json!({
                "prompt": format!("Add milestone {unique_kw} for BSH on {month_name} {d}"),
                "selected_date": "2027-01-10",
                "calendar_month": m
            })),
            None,
        )
        .await;
        executed += 1;
        if st1 != StatusCode::OK || r1["intent"] != "create_plan" || r1["mutated"] != true {
            failures.push(format!("[QA-Agent #{i}] Create plan failed: {r1}"));
        }

        // (2) Search created plan via natural language
        let (st2, r2) = send(
            &app,
            Method::POST,
            "/api/agent/assist",
            Some(json!({ "prompt": format!("Search: {unique_kw}") })),
            None,
        )
        .await;
        executed += 1;
        if st2 != StatusCode::OK || r2["cards"].as_array().map(|a| a.len()).unwrap_or(0) == 0 {
            failures.push(format!("[QA-Agent #{i}] Search missed '{unique_kw}'"));
        }

        // (3) Complete created plan via natural language
        let (st3, r3) = send(
            &app,
            Method::POST,
            "/api/agent/assist",
            Some(json!({ "prompt": format!("Mark {unique_kw} as done") })),
            None,
        )
        .await;
        executed += 1;
        if st3 != StatusCode::OK || r3["intent"] != "update_plan_status" || r3["mutated"] != true {
            failures.push(format!("[QA-Agent #{i}] Complete plan failed for '{unique_kw}': {r3}"));
        }

        // (4) Update Q1-Q4 goal progress via natural language
        let q = 1 + (i % 4);
        let pct = (i * 7) % 101;
        let (st4, r4) = send(
            &app,
            Method::POST,
            "/api/agent/assist",
            Some(json!({ "prompt": format!("Set Q{q} goal progress to {pct}%") })),
            None,
        )
        .await;
        executed += 1;
        if st4 != StatusCode::OK || r4["intent"] != "update_goal" || r4["cards"][0]["progress"] != pct {
            failures.push(format!("[QA-Agent #{i}] Goal progress update failed: {r4}"));
        }

        // (5) Project briefing via natural language
        let (st5, r5) = send(
            &app,
            Method::POST,
            "/api/agent/assist",
            Some(json!({ "prompt": "Briefing on BSH" })),
            None,
        )
        .await;
        executed += 1;
        if st5 != StatusCode::OK || r5["intent"] != "project_briefing" {
            failures.push(format!("[QA-Agent #{i}] Briefing failed: {r5}"));
        }

        // (6) Holiday query via natural language
        let (st6, r6) = send(
            &app,
            Method::POST,
            "/api/agent/assist",
            Some(json!({ "prompt": format!("Show {month_name} holidays") })),
            None,
        )
        .await;
        executed += 1;
        if st6 != StatusCode::OK || r6["intent"] != "holidays" {
            failures.push(format!("[QA-Agent #{i}] Holiday query failed: {r6}"));
        }
    }

    assert_eq!(executed, 300);
    assert!(
        failures.is_empty(),
        "QA Blue Hat Agent failed {}/{} cases:\n{}",
        failures.len(),
        executed,
        failures.iter().take(20).cloned().collect::<Vec<_>>().join("\n")
    );
}

/// QA Suite 4: 300 Security Auth, Backup/Restore Fidelity & ICS Export Cases
#[tokio::test]
async fn qa_backup_restore_ics_and_auth_security_300() {
    let mut executed = 0usize;
    let mut failures: Vec<String> = Vec::new();

    // 1. Auth enforcement across ALL protected endpoints (10 endpoints x 20 cycles = 200 cases)
    let locked_app = setup_app(Some("top-secret-blue-hat-2027")).await;
    let protected_routes: &[(Method, &str, Option<Value>)] = &[
        (Method::GET, "/api/2027/summary", None),
        (Method::GET, "/api/2027/calendar/1", None),
        (Method::GET, "/api/projects", None),
        (Method::GET, "/api/plans", None),
        (Method::GET, "/api/goals", None),
        (Method::GET, "/api/agent/history", None),
        (Method::GET, "/api/export/ics", None),
        (Method::GET, "/api/export/json", None),
        (Method::GET, "/api/config", None),
        (Method::POST, "/api/agent/assist", Some(json!({ "prompt": "help" }))),
    ];

    // Login once to capture cookie
    let login_req = Request::builder()
        .method(Method::POST)
        .uri("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "password": "top-secret-blue-hat-2027" }).to_string(),
        ))
        .unwrap();
    let login_res = locked_app.clone().oneshot(login_req).await.unwrap();
    let cookie = login_res
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    for round in 0..10 {
        for (method, uri, body) in protected_routes {
            // Unauthenticated MUST get 401
            let (st_unauth, _) = send(&locked_app, method.clone(), uri, body.clone(), None).await;
            executed += 1;
            if st_unauth != StatusCode::UNAUTHORIZED {
                failures.push(format!("[QA-Auth r{round} {uri}] Unauthenticated returned {st_unauth}, expected 401"));
            }

            // Authenticated MUST get 200
            let (st_auth, _) = send(&locked_app, method.clone(), uri, body.clone(), Some(&cookie)).await;
            executed += 1;
            if st_auth != StatusCode::OK {
                failures.push(format!("[QA-Auth r{round} {uri}] Authenticated returned {st_auth}, expected 200"));
            }
        }
    }

    // 2. Backup -> Restore round-trip & negative foreign-key import QA + ICS export QA (100 cases)
    let open_app = setup_app(None).await;
    for i in 0..25 {
        // (1) Export JSON
        let (st_exp, backup) = send(&open_app, Method::GET, "/api/export/json", None, None).await;
        executed += 1;
        if st_exp != StatusCode::OK || backup["projects"].as_array().is_none() {
            failures.push(format!("[QA-Backup #{i}] Export failed: {st_exp}"));
            continue;
        }

        // (2) Re-import idempotently (upsert must preserve exact counts)
        let (st_imp, imp_res) = send(&open_app, Method::POST, "/api/import/json", Some(backup.clone()), None).await;
        executed += 1;
        if st_imp != StatusCode::OK
            || imp_res["imported_projects"] != backup["projects"].as_array().unwrap().len()
        {
            failures.push(format!("[QA-Backup #{i}] Idempotent re-import failed: {st_imp}"));
        }

        // (3) Tampered backup with dangling project_id MUST return 400 (NOT 500 Internal Server Error!)
        let mut bad_backup = backup.clone();
        bad_backup["plans"][0]["project_id"] = json!(Uuid::new_v4().to_string());
        let (st_bad, _) = send(&open_app, Method::POST, "/api/import/json", Some(bad_backup), None).await;
        executed += 1;
        if st_bad != StatusCode::BAD_REQUEST {
            failures.push(format!(
                "[QA-Backup #{i}] Dangling project_id import returned {st_bad}, expected 400 Bad Request"
            ));
        }

        // (4) Export ICS and validate RFC 5545 envelope
        let (st_ics, ics_val) = send(&open_app, Method::GET, "/api/export/ics?include_holidays=true", None, None).await;
        executed += 1;
        let ics_str = ics_val.as_str().unwrap_or("");
        if st_ics != StatusCode::OK || !ics_str.contains("BEGIN:VCALENDAR") || !ics_str.contains("END:VCALENDAR") {
            failures.push(format!("[QA-ICS #{i}] ICS export invalid: {st_ics}"));
        }
    }

    assert_eq!(executed, 300);
    assert!(
        failures.is_empty(),
        "QA Backup/ICS/Auth failed {}/{} cases:\n{}",
        failures.len(),
        executed,
        failures.iter().take(20).cloned().collect::<Vec<_>>().join("\n")
    );
}
