use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use blue_santa_hat::{auth::AuthConfig, build_app, db, handlers::AppState};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

async fn setup_app(password: Option<&str>) -> axum::Router {
    let pool = db::init_db("sqlite::memory:").await.unwrap();
    let auth = AuthConfig::with_password(password.map(str::to_string));
    build_app(AppState { pool, auth })
}

async fn json_body(res: axum::response::Response) -> Value {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn test_health_and_config_endpoints() {
    let app = setup_app(None).await;

    let res = app
        .clone()
        .oneshot(Request::builder().uri("/api/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = json_body(res).await;
    assert_eq!(body["status"], "ok");
    assert_eq!(body["year"], 2027);

    let cfg_res = app
        .oneshot(Request::builder().uri("/api/config").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(cfg_res.status(), StatusCode::OK);
    let cfg = json_body(cfg_res).await;
    assert_eq!(cfg["auth_enabled"], false);
}

#[tokio::test]
async fn test_projects_overview_and_recurring_plan_creation() {
    let app = setup_app(None).await;

    // 1. Seeded projects overview (single-query aggregation)
    let res = app
        .clone()
        .oneshot(Request::builder().uri("/api/projects").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let projects = json_body(res).await;
    assert_eq!(projects.as_array().unwrap().len(), 4);
    let first_proj_id = projects[0]["id"].as_str().unwrap().to_string();

    // 2. Create a weekly recurring plan (4 occurrences)
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/plans")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "date": "2027-05-03",
                "title": "Weekly Architecture Review",
                "category": "Dev",
                "priority": "High",
                "project_id": first_proj_id,
                "repeat": "Weekly",
                "repeat_count": 4
            })
            .to_string(),
        ))
        .unwrap();
    let create_res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);

    // 3. Verify all 4 occurrences exist in May
    let list_res = app
        .oneshot(
            Request::builder()
                .uri("/api/plans?month=5&q=Architecture")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_res.status(), StatusCode::OK);
    let plans = json_body(list_res).await;
    assert_eq!(plans.as_array().unwrap().len(), 4);
}

#[tokio::test]
async fn test_agent_recurring_batch_shift_search_and_persistent_history() {
    let app = setup_app(None).await;

    // 1. Recurring schedule via natural language
    let req1 = Request::builder()
        .method(Method::POST)
        .uri("/api/agent/assist")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "prompt": "Add weekly standup 3 times for BSH starting Jan 5",
                "selected_date": "2027-01-04",
                "calendar_month": 1
            })
            .to_string(),
        ))
        .unwrap();
    let r1 = json_body(app.clone().oneshot(req1).await.unwrap()).await;
    assert_eq!(r1["intent"], "create_recurring_plans");
    assert_eq!(r1["mutated"], true);
    assert_eq!(r1["cards"].as_array().unwrap().len(), 3);

    // 2. Batch shift March plans forward by 1 week
    let req2 = Request::builder()
        .method(Method::POST)
        .uri("/api/agent/assist")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "prompt": "Push all March plans back 1 week",
                "selected_date": "2027-03-01",
                "calendar_month": 3
            })
            .to_string(),
        ))
        .unwrap();
    let r2 = json_body(app.clone().oneshot(req2).await.unwrap()).await;
    assert_eq!(r2["intent"], "batch_shift_plans");
    assert_eq!(r2["mutated"], true);

    // 3. Keyword search
    let req3 = Request::builder()
        .method(Method::POST)
        .uri("/api/agent/assist")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "prompt": "Search: standup" }).to_string(),
        ))
        .unwrap();
    let r3 = json_body(app.clone().oneshot(req3).await.unwrap()).await;
    assert_eq!(r3["intent"], "search_plans");
    assert_eq!(r3["cards"].as_array().unwrap().len(), 3);

    // 4. Persistent chat history recorded (3 user + 3 assistant = 6)
    let hist_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/agent/history")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let hist = json_body(hist_res).await;
    assert_eq!(hist.as_array().unwrap().len(), 6);

    // 5. Clear chat history
    let del_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri("/api/agent/history")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_res.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn test_ics_export_and_json_backup_restore() {
    let app = setup_app(None).await;

    // 1. Export RFC 5545 ICS calendar
    let ics_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/export/ics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ics_res.status(), StatusCode::OK);
    let ics_text = String::from_utf8(
        ics_res.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
    .unwrap();
    assert!(ics_text.contains("BEGIN:VCALENDAR"));
    assert!(ics_text.contains("BEGIN:VEVENT"));
    assert!(ics_text.contains("END:VCALENDAR"));

    // 2. Export JSON backup and restore into a brand new app instance
    let backup_res = app
        .oneshot(
            Request::builder()
                .uri("/api/export/json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(backup_res.status(), StatusCode::OK);
    let backup_bytes = backup_res.into_body().collect().await.unwrap().to_bytes();

    let fresh_app = setup_app(None).await;
    let import_res = fresh_app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/import/json")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(backup_bytes))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(import_res.status(), StatusCode::OK);
    let import_summary = json_body(import_res).await;
    assert_eq!(import_summary["imported_projects"], 4);
    assert_eq!(import_summary["imported_plans"], 14);
}

#[tokio::test]
async fn test_auth_middleware_and_session_cookie_flow() {
    let app = setup_app(Some("winter-secret-2027")).await;

    // 1. Protected route blocked without cookie/bearer
    let unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/projects")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // 2. Wrong password rejected
    let bad_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "password": "wrong" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_login.status(), StatusCode::UNAUTHORIZED);

    // 3. Correct password sets HttpOnly session cookie
    let good_login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "password": "winter-secret-2027" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(good_login.status(), StatusCode::OK);
    let set_cookie = good_login
        .headers()
        .get(header::SET_COOKIE)
        .expect("Set-Cookie header missing")
        .to_str()
        .unwrap()
        .to_string();
    let cookie_pair = set_cookie.split(';').next().unwrap().to_string();

    // 4. Subsequent request with session cookie succeeds
    let authed = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/projects")
                .header(header::COOKIE, cookie_pair)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(authed.status(), StatusCode::OK);

    // 5. RFC 6750 case-insensitive lowercase `bearer` scheme succeeds
    let bearer_authed = app
        .oneshot(
            Request::builder()
                .uri("/api/projects")
                .header(header::AUTHORIZATION, "bearer winter-secret-2027")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bearer_authed.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_nullable_field_unlink_and_clear_dates() {
    let app = setup_app(None).await;

    // 1. Create project with start_date and target_date
    let create_proj = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/projects")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "name": "Nullable Test",
                        "code": "NULL",
                        "start_date": "2027-02-01",
                        "target_date": "2027-05-01"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let proj = json_body(create_proj).await;
    let pid = proj["id"].as_str().unwrap().to_string();

    // 2. PUT with explicit null clears start_date/target_date
    let clear_dates = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(format!("/api/projects/{pid}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "start_date": null, "target_date": null }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(clear_dates.status(), StatusCode::OK);
    let cleared = json_body(clear_dates).await;
    assert!(cleared["start_date"].is_null());
    assert!(cleared["target_date"].is_null());

    // 3. Create plan linked to project, then preserve on title-only PUT, then unlink with explicit null
    let create_plan = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/plans")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "date": "2027-03-10",
                        "title": "Linked Plan",
                        "category": "Dev",
                        "project_id": pid
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let plan = json_body(create_plan).await;
    let plan_id = plan["id"].as_str().unwrap().to_string();
    assert_eq!(plan["project_id"], pid);

    // Omitting project_id must KEEP existing link
    let keep_link = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(format!("/api/plans/{plan_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "title": "Renamed Plan" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let kept = json_body(keep_link).await;
    assert_eq!(kept["project_id"], pid);

    // Explicit null must UNLINK project_id
    let unlink_plan = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(format!("/api/plans/{plan_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "project_id": null }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let unlinked = json_body(unlink_plan).await;
    assert!(unlinked["project_id"].is_null());

    // 4. Same unlink check for annual_goals
    let create_goal = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/goals")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "quarter": 2,
                        "title": "Linked Goal",
                        "progress": 20,
                        "project_id": pid
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let goal = json_body(create_goal).await;
    let gid = goal["id"].as_str().unwrap().to_string();

    let unlink_goal = app
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(format!("/api/goals/{gid}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "project_id": null }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let unlinked_goal = json_body(unlink_goal).await;
    assert!(unlinked_goal["project_id"].is_null());
}

#[tokio::test]
async fn test_security_validation_hex_color_lengths_and_chat_order() {
    let app = setup_app(None).await;

    // 1. Non-hex CSS injection color falls back to safe #38bdf8
    let proj_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/projects")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "name": "Color Test", "code": "CLR", "color": "#123;bg" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let proj = json_body(proj_res).await;
    assert_eq!(proj["color"], "#38bdf8");

    // 2. Oversized plan title (>200 chars) and agent prompt (>1000 chars) rejected with 400
    let long_title = "A".repeat(205);
    let bad_plan = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/plans")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "date": "2027-01-10", "title": long_title, "category": "Dev" })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_plan.status(), StatusCode::BAD_REQUEST);

    let long_prompt = "A".repeat(1005);
    let bad_prompt = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/agent/assist")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "prompt": long_prompt }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_prompt.status(), StatusCode::BAD_REQUEST);

    // 3. Invalid backup hex color rejected with 400
    let bad_backup = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/import/json")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "version": "0.2.0",
                        "exported_at": "2027-01-01T00:00:00Z",
                        "projects": [{
                            "id": "11111111-1111-4111-8111-111111111111",
                            "name": "Evil",
                            "code": "EVL",
                            "color": "#zzzzzz",
                            "status": "Active",
                            "start_date": null,
                            "target_date": null,
                            "description": null
                        }],
                        "plans": [],
                        "goals": []
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_backup.status(), StatusCode::BAD_REQUEST);

    // 4. Rapid agent calls maintain strict user -> assistant ordering
    let months = ["January", "February", "March", "April", "May"];
    for month_name in months {
        let _ = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/agent/assist")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({ "prompt": format!("Show {month_name} holidays") }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
    }
    let hist = json_body(
        app.oneshot(
            Request::builder()
                .uri("/api/agent/history")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap(),
    )
    .await;
    let arr = hist.as_array().unwrap();
    assert_eq!(arr.len(), 10);
    for pair in arr.chunks(2) {
        assert_eq!(pair[0]["role"], "user");
        assert_eq!(pair[1]["role"], "assistant");
    }
}

#[tokio::test]
async fn test_logout_revokes_token_and_login_rate_limits_bruteforce() {
    let app = setup_app(Some("winter-secret-2027")).await;

    // 1. Login and confirm cookie grants access
    let login_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "password": "winter-secret-2027" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_res.status(), StatusCode::OK);
    let cookie_pair = login_res
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    let ok_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/projects")
                .header(header::COOKIE, &cookie_pair)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_res.status(), StatusCode::OK);

    // 2. Logout must revoke the session token server-side
    let logout_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/auth/logout")
                .header(header::COOKIE, &cookie_pair)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout_res.status(), StatusCode::OK);

    let replay_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/projects")
                .header(header::COOKIE, &cookie_pair)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(replay_res.status(), StatusCode::UNAUTHORIZED);

    // 3. Brute-force protection: 10 wrong attempts -> 401, 11th -> 429 Too Many Requests
    for _ in 0..10 {
        let bad = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/auth/login")
                    .header("x-forwarded-for", "203.0.113.77")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(json!({ "password": "wrong" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);
    }
    let throttled = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/auth/login")
                .header("x-forwarded-for", "203.0.113.77")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "password": "wrong" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(throttled.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn test_rfc5545_vevent_status_and_filtered_ics_export() {
    let app = setup_app(None).await;

    // Seeded plans include Done items; VEVENT must never emit VTODO-only STATUS:COMPLETED
    let ics_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/export/ics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let ics_text = String::from_utf8(
        ics_res.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
    .unwrap();
    assert!(!ics_text.contains("STATUS:COMPLETED"));
    assert!(ics_text.contains("STATUS:CONFIRMED"));

    // Milestone-only export omits national holidays by default
    let ms_ics_res = app
        .oneshot(
            Request::builder()
                .uri("/api/export/ics?milestone_only=true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let ms_ics = String::from_utf8(
        ms_ics_res
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(!ms_ics.contains("CATEGORIES:Holiday"));
    assert!(ms_ics.contains("SUMMARY:★"));
}

#[tokio::test]
async fn test_unicode_search_nullable_notes_replace_restore_and_one_time_seed() {
    let app = setup_app(None).await;

    // 1. Non-ASCII Unicode uppercase search ("İSTANBUL", "ÜBER") + x-created-count header
    let create_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/plans")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "date": "2027-06-10",
                        "title": "ÜBER İSTANBUL Deploy",
                        "category": "Dev",
                        "note": "Initial note",
                        "repeat": "Weekly",
                        "repeat_count": 2
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);
    assert_eq!(
        create_res
            .headers()
            .get("x-created-count")
            .unwrap()
            .to_str()
            .unwrap(),
        "2"
    );
    let created_plan = json_body(create_res).await;
    let plan_id = created_plan["id"].as_str().unwrap().to_string();

    let search_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/plans?q=%C3%9CBER")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let found = json_body(search_res).await;
    assert_eq!(found.as_array().unwrap().len(), 2);

    // 2. Explicit JSON null clears note & description on PUT
    let cleared_plan = json_body(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri(format!("/api/plans/{plan_id}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(json!({ "note": null }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(cleared_plan["note"].is_null());

    // 3. Snapshot replace restore (?mode=replace) removes extra rows instead of merging duplicates
    let single_proj_id = "22222222-2222-4222-8222-222222222222";
    let replace_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/import/json?mode=replace")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "version": "0.2.0",
                        "exported_at": "2027-01-01T00:00:00Z",
                        "projects": [{
                            "id": single_proj_id,
                            "name": "Clean Snapshot",
                            "code": "SNAP",
                            "color": "#38bdf8",
                            "status": "Active",
                            "start_date": "2027-01-01",
                            "target_date": "2027-12-31",
                            "description": "Restore only"
                        }],
                        "plans": [],
                        "goals": []
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(replace_res.status(), StatusCode::OK);

    let after_projects = json_body(
        app.oneshot(
            Request::builder()
                .uri("/api/projects")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap(),
    )
    .await;
    assert_eq!(after_projects.as_array().unwrap().len(), 1);

    // 4. One-time seed tracking: deleting all projects & plans must NOT re-seed on restart
    let tmp_db = std::env::temp_dir().join(format!("bsh_seed_test_{}.db", uuid::Uuid::new_v4()));
    let db_url = format!("sqlite://{}", tmp_db.to_string_lossy().replace('\\', "/"));
    {
        let pool = db::init_db(&db_url).await.unwrap();
        for p in db::list_raw_projects(&pool).await.unwrap() {
            db::delete_project(&pool, p.id).await.unwrap();
        }
        for pl in db::list_plans(&pool, &Default::default()).await.unwrap() {
            db::delete_plan(&pool, pl.id).await.unwrap();
        }
        assert_eq!(db::list_goals(&pool, None).await.unwrap().len(), 5);
        pool.close().await;
    }
    {
        let pool2 = db::init_db(&db_url).await.unwrap();
        assert_eq!(db::list_raw_projects(&pool2).await.unwrap().len(), 0);
        assert_eq!(
            db::list_plans(&pool2, &Default::default())
                .await
                .unwrap()
                .len(),
            0
        );
        // Existing goals must NOT be duplicated on restart
        assert_eq!(db::list_goals(&pool2, None).await.unwrap().len(), 5);
        pool2.close().await;
    }
    for ext in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{}", tmp_db.to_string_lossy(), ext));
    }
}

#[tokio::test]
async fn test_hackmas_2026_calendar_and_english_agent() {
    let app = setup_app(None).await;

    // 1. Dec 2026 calendar endpoint returns seeded hack-mas sprint tasks
    let cal_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/calendar/2026/12")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cal_res.status(), StatusCode::OK);
    let cal = json_body(cal_res).await;
    assert_eq!(cal["year"], 2026);
    assert_eq!(cal["month"], 12);
    assert_eq!(cal["plans"].as_array().unwrap().len(), 3);

    // 2. Date boundary: 2026-12-31 is accepted while 2026-11-30 is rejected
    let ok_plan = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/plans")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "date": "2026-12-31",
                        "title": "hack-mas Final Pitch",
                        "category": "Work",
                        "is_milestone": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_plan.status(), StatusCode::CREATED);

    let bad_plan = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/plans")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "date": "2026-11-30",
                        "title": "Too Early",
                        "category": "Work"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_plan.status(), StatusCode::BAD_REQUEST);

    // 3. English Blue Hat Agent prompts for hack-mas & 2027
    let agent_create = json_body(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/agent/assist")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({
                            "prompt": "Add milestone Devfolio Video for HACK on Dec 31, 2026",
                            "selected_date": "2026-12-31",
                            "calendar_month": 12
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(agent_create["intent"], "create_plan");
    assert_eq!(agent_create["mutated"], true);
    assert_eq!(agent_create["cards"][0]["date"], "2026-12-31");

    // Regression: while anchored on 2026-12-31, omitted-year months Jan..Nov must resolve to 2027
    let agent_march = json_body(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/agent/assist")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({
                            "prompt": "Add milestone Final Review for BSH on March 20",
                            "selected_date": "2026-12-31",
                            "calendar_month": 12
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(agent_march["intent"], "create_plan");
    assert_eq!(agent_march["mutated"], true);
    assert_eq!(agent_march["cards"][0]["date"], "2027-03-20");

    let agent_free = json_body(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/agent/assist")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({
                            "prompt": "Recommend free weekdays in February",
                            "calendar_month": 2
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(agent_free["intent"], "free_slots");
    assert!(!agent_free["cards"].as_array().unwrap().is_empty());

    let agent_brief = json_body(
        app.oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/agent/assist")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "prompt": "Briefing on HACK" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap(),
    )
    .await;
    assert_eq!(agent_brief["intent"], "project_briefing");
}

#[tokio::test]
async fn test_agent_word_boundaries_goal_scoring_delete_and_static_404() {
    let app = setup_app(None).await;

    // 1. "Trust" must NOT match "RUST" project code or strip "rus" from the title
    let r_trust = json_body(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/agent/assist")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({
                            "prompt": "Add Trust Security Audit on March 5",
                            "selected_date": "2027-03-01",
                            "calendar_month": 3
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(r_trust["intent"], "create_plan");
    assert_eq!(r_trust["cards"][0]["title"], "Trust Security Audit");
    assert!(r_trust["cards"][0]["project_id"].is_null());

    // 2. Multiple Q1 goals: the Q1 RUST goal progress prompt must update the RUST goal, not the BSH goal
    let projects = json_body(
        app.clone()
            .oneshot(
                Request::builder()
                    .uri("/api/projects")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let rust_pid = projects
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["code"] == "RUST")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/goals")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "quarter": 1,
                        "title": "Q1 Rust Deep Benchmark",
                        "progress": 10,
                        "project_id": rust_pid
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    let r_goal = json_body(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/agent/assist")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({ "prompt": "Set Q1 RUST goal progress to 88%" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(r_goal["intent"], "update_goal");
    assert_eq!(r_goal["cards"][0]["project_id"], rust_pid);
    assert_eq!(r_goal["cards"][0]["progress"], 88);

    // 3. Goal delete & stopword-safe plan delete & question routing
    let r_del_goal = json_body(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/agent/assist")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(json!({ "prompt": "Delete Q4 goal" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(r_del_goal["intent"], "delete_goal");

    let r_missing_plan = json_body(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/agent/assist")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({ "prompt": "Delete NonexistentTestTask" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(r_missing_plan["intent"], "plan_not_found");
    assert_eq!(r_missing_plan["mutated"], false);

    let r_question = json_body(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/agent/assist")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({ "prompt": "Check March 15 plans?" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(r_question["intent"], "query_date");
    assert_eq!(r_question["mutated"], false);

    // 4. Missing static asset returns 404 while SPA route returns 200 HTML
    let missing_asset = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/nonexistent.js")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing_asset.status(), StatusCode::NOT_FOUND);

    let spa_route = app
        .oneshot(
            Request::builder()
                .uri("/calendar")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(spa_route.status(), StatusCode::OK);
}
