use axum::http::{header, HeaderMap, HeaderValue};
use blue_santa_hat::{
    agent::{
        clean_plan_title, detect_recurrence, parse_date_from_text, parse_month_range,
        process_prompt, AgentRequest,
    },
    auth::AuthConfig,
    calendar::{expand_recurrence_dates, get_month_meta, holidays_for_month, korean_holidays_2027},
    db,
    export::build_ics_calendar,
    models::{GoalStatus, PlanItem, Priority, Project, ProjectOverview, ProjectStatus, RepeatFrequency},
};
use chrono::{Datelike, NaiveDate};
use std::collections::HashSet;
use uuid::Uuid;

/// Deterministic PRNG (xorshift64) so all 10,000 QC cases are reproducible
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn range(&mut self, max: usize) -> usize {
        (self.next() as usize) % max
    }
}

/// QC Suite 1: 2,500 Calendar, Date Boundary & Recurrence Cases
#[test]
fn qc_calendar_and_recurrence_2500() {
    let mut executed = 0usize;
    let mut failures: Vec<String> = Vec::new();

    // 1. Year/month boundary matrix (400 cases)
    for year in 2020..2040 {
        let mut year_days = 0u32;
        for month in 0..=19u32 {
            executed += 1;
            let meta = get_month_meta(year, month);
            if (1..=12).contains(&month) {
                match meta {
                    Some(m) => {
                        if m.first_weekday > 6 {
                            failures.push(format!("Invalid weekday for {year}-{month}"));
                        }
                        if !(28..=31).contains(&m.days_in_month) {
                            failures.push(format!("Invalid days_in_month for {year}-{month}"));
                        }
                        year_days += m.days_in_month;
                    }
                    None => failures.push(format!("Expected Some for valid {year}-{month}")),
                }
            } else if meta.is_some() {
                failures.push(format!("Expected None for invalid {year}-{month}"));
            }
        }
        let expected_days = if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
            366
        } else {
            365
        };
        if year_days != expected_days {
            failures.push(format!("Year {year} summed to {year_days} != {expected_days}"));
        }
    }

    // 2. All 365 days of 2027 x recurrence variants (2,000 cases)
    let freqs = [
        RepeatFrequency::None,
        RepeatFrequency::Weekly,
        RepeatFrequency::Biweekly,
        RepeatFrequency::Monthly,
    ];
    let counts = [None, Some(0), Some(1), Some(4), Some(12), Some(24), Some(99)];
    let mut rng = Rng(0x2027_0001);
    let jan1 = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
    let dec31 = NaiveDate::from_ymd_opt(2027, 12, 31).unwrap();

    for i in 0..2000 {
        executed += 1;
        let day_offset = (i % 365) as i64;
        let start = jan1 + chrono::Duration::days(day_offset);
        let freq = &freqs[rng.range(freqs.len())];
        let cnt = counts[rng.range(counts.len())];

        let expanded = expand_recurrence_dates(start, freq, cnt);
        if expanded.is_empty() || expanded.len() > 24 {
            failures.push(format!("Recurrence size out of bounds: {}", expanded.len()));
        }
        if expanded[0] != start {
            failures.push(format!("First recurrence date mismatch: {:?} != {:?}", expanded[0], start));
        }
        for w in expanded.windows(2) {
            if w[1] <= w[0] {
                failures.push(format!("Non-monotonic recurrence: {:?} -> {:?}", w[0], w[1]));
            }
        }
        for d in &expanded {
            if *d < jan1 || *d > dec31 {
                failures.push(format!("Recurrence escaped 2027: {d}"));
            }
        }
    }

    // 3. 2027 Holiday consistency checks (100 cases)
    let all_holidays = korean_holidays_2027();
    let mut by_month_total = 0usize;
    for m in 1..=12u32 {
        by_month_total += holidays_for_month(m).len();
    }
    for i in 0..100 {
        executed += 1;
        let h = &all_holidays[i % all_holidays.len()];
        if h.date.year() != 2027 || h.name.trim().is_empty() {
            failures.push(format!("Bad holiday entry: {:?}", h));
        }
    }
    if by_month_total != all_holidays.len() {
        failures.push(format!("Holiday month sum {by_month_total} != {}", all_holidays.len()));
    }

    assert_eq!(executed, 2500);
    assert!(
        failures.is_empty(),
        "QC Calendar failed {}/{} cases:\n{}",
        failures.len(),
        executed,
        failures.iter().take(20).cloned().collect::<Vec<_>>().join("\n")
    );
}

/// QC Suite 2: 4,000 Blue Hat NLP Parser, Unicode & Fuzz Cases
#[tokio::test]
async fn qc_agent_nlp_and_fuzz_4000() {
    let mut executed = 0usize;
    let mut failures: Vec<String> = Vec::new();
    let mut rng = Rng(0xB10E_5A47);

    // Sample project with ASCII name and short code
    let sample_proj = ProjectOverview {
        project: Project {
            id: Uuid::new_v4(),
            name: "Blue Santa hat 2027".into(),
            code: "BSH".into(),
            color: "#38bdf8".into(),
            status: ProjectStatus::Active,
            start_date: NaiveDate::from_ymd_opt(2027, 1, 1),
            target_date: NaiveDate::from_ymd_opt(2027, 3, 31),
            description: None,
        },
        total_plans: 0,
        planned_count: 0,
        in_progress_count: 0,
        done_count: 0,
        milestone_count: 0,
        done_milestone_count: 0,
        completion_rate: 0,
        next_milestone: None,
    };

    // 1. Title cleaning preservation QC (500 cases)
    // Titles containing edge words like 'On', 'For', 'In', 'At' internally MUST NOT be corrupted!
    let critical_titles = [
        ("Add BSH Energy Efficiency Audit on March 15", "Energy Efficiency Audit"),
        ("Add On-Premise Filter Upgrade on April 2", "On-Premise Filter Upgrade"),
        ("Add In-Memory Editor Optimization on May 10", "In-Memory Editor Optimization"),
        ("Add For-Loop API Error Handling on June 1", "For-Loop API Error Handling"),
        ("Add At-Scale Village Festival Volunteer on July 12", "At-Scale Village Festival Volunteer"),
        ("Add Puzzle Game Prototype on August 20", "Puzzle Game Prototype"),
        ("Add Winter Edition UI Audit on September 5", "Winter Edition UI Audit"),
        ("Add [BSH] Agent Test on October 10", "Agent Test"),
        ("Add 2027-11-11 Pepero Event on November 11", "Pepero Event"),
        ("Add Christmas Eve Party on December 24", "Christmas Eve Party"),
    ];
    for i in 0..500 {
        executed += 1;
        let (prompt, expected) = critical_titles[i % critical_titles.len()];
        let cleaned = clean_plan_title(prompt, Some(&sample_proj));
        if cleaned != expected {
            failures.push(format!(
                "[TitleClean #{i}] prompt='{prompt}' => got '{cleaned}', expected '{expected}'"
            ));
        }
    }

    // 2. Unicode case-folding stress (Turkish İ, Kelvin K, German ß, Emoji) (500 cases)
    let unicode_traps = [
        "Add İSTANBUL BSH Deploy Check",
        "İstanbul Blue Santa hat 2027 Release",
        "Add Straße ß BSH Test",
        "Kelvin Thermometer BSH Check",
        "Add 🎅❄️🔥 BSH 2027 Winter Sprint",
        "BSH İİİİİİİİ Check",
    ];
    for i in 0..500 {
        executed += 1;
        let input = unicode_traps[i % unicode_traps.len()];
        let res = std::panic::catch_unwind(|| clean_plan_title(input, Some(&sample_proj)));
        match res {
            Ok(title) => {
                if title.trim().is_empty() {
                    failures.push(format!("[Unicode #{i}] Empty title for '{input}'"));
                }
            }
            Err(_) => failures.push(format!("[Unicode #{i}] PANIC on '{input}'")),
        }
    }

    // 3. Date & Range & Recurrence parser fuzzing (2,500 cases)
    let anchor = NaiveDate::from_ymd_opt(2027, 6, 15).unwrap();
    let date_templates = [
        "2027-02-28 Check",
        "2027-02-29 NotLeap",
        "2027-02-30 InvalidDay",
        "2027-13-01 InvalidMonth",
        "13/45 BadDate",
        "Feb 28 Deadline",
        "Feb 29 Deadline",
        "0/0",
        "3/15 Review",
        "12/31 YearEnd",
        "Lunar New Year Gathering",
        "Chuseok Holiday",
        "Christmas Party",
        "Deploy tomorrow",
        "Meeting day after tomorrow",
        "Standup next Monday",
        "Retro this Friday",
        "Closing at end of April",
        "Start in early August",
        "Midterm in mid September",
    ];
    for i in 0..2500 {
        executed += 1;
        let sample = date_templates[i % date_templates.len()];
        let parsed = parse_date_from_text(sample, anchor);
        if (sample.contains("2027-02-29")
            || sample.contains("2027-02-30")
            || sample.contains("13/45")
            || sample.contains("0/0"))
            && parsed.is_some()
        {
            failures.push(format!(
                "[DateFuzz #{i}] Should reject invalid date '{sample}', got {:?}",
                parsed
            ));
        }
        if let Some(d) = parsed {
            if d.year() != 2027 {
                failures.push(format!("[DateFuzz #{i}] Date outside 2027: {d}"));
            }
        }
        let _ = parse_month_range(sample);
        let _ = detect_recurrence(&sample.to_lowercase());
    }

    // 4. Live async process_prompt fuzzing against in-memory SQLite (500 cases)
    let pool = db::init_db("sqlite::memory:").await.unwrap();
    let adversarial_prompts = [
        "",
        "   ",
        "'; DROP TABLE plans; --",
        "<script>alert('xss')</script>",
        "Push all March plans back 0 days",
        "Push all December plans back 99 weeks",
        "Move all January plans 99 weeks earlier",
        "Search: %",
        "Search: _",
        "Search: 100%",
        "Set Q1 goal progress to 999%",
        "Add milestone Energy Check for BSH on March 15",
        "Create project ''",
        "Create project 'Test' (code T1) from August 31 to May 1",
        "Add weekly standup 0 times starting Jan 5",
        "Add weekly standup 99 times starting Jan 5",
        "Recommend free weekdays in February",
        "Show 2027 all holidays",
        "help",
        "Briefing on BSH",
    ];
    for i in 0..500 {
        executed += 1;
        let p = if i < adversarial_prompts.len() * 15 {
            adversarial_prompts[i % adversarial_prompts.len()].to_string()
        } else {
            // Synthesize random noisy prompt
            let tokens = ["March", "15", "BSH", "milestone", "add", "search", "shift", "0 days", "İ", "%", "_", "done", "delete", "🚀"];
            let len = 1 + rng.range(6);
            (0..len)
                .map(|_| tokens[rng.range(tokens.len())])
                .collect::<Vec<_>>()
                .join(" ")
        };

        let resp = process_prompt(
            &pool,
            AgentRequest {
                prompt: p.clone(),
                selected_date: NaiveDate::from_ymd_opt(2027, 1, 10),
                calendar_month: Some(1),
                selected_project_id: None,
            },
        )
        .await;

        match resp {
            Ok(r) => {
                if r.reply.trim().is_empty() {
                    failures.push(format!("[AgentFuzz #{i}] Empty reply for '{p}'"));
                }
                // Check specific QC invariants:
                // (a) Searching for literal "%" or "_" must NOT return all plans as SQL wildcard match!
                if p == "Search: %" && !r.cards.is_empty() {
                    failures.push(format!(
                        "[AgentFuzz #{i}] SQL LIKE wildcard bug: searching literal '%' matched {} plans!",
                        r.cards.len()
                    ));
                }
                if p == "Search: _" && !r.cards.is_empty() {
                    failures.push(format!(
                        "[AgentFuzz #{i}] SQL LIKE wildcard bug: searching literal '_' matched {} plans!",
                        r.cards.len()
                    ));
                }
                // (b) 0-day shift must NOT claim to have mutated plans!
                if p == "Push all March plans back 0 days" && r.mutated {
                    failures.push(format!(
                        "[AgentFuzz #{i}] Zero-day batch shift should be rejected as no-op, not mutated!"
                    ));
                }
            }
            Err(e) => failures.push(format!("[AgentFuzz #{i}] DB error on '{p}': {e}")),
        }

        // Keep memory DB tidy during high-volume fuzz
        if i % 100 == 99 {
            let _ = db::clear_agent_messages(&pool).await;
        }
    }

    assert_eq!(executed, 4000);
    assert!(
        failures.is_empty(),
        "QC Agent NLP failed {}/{} cases:\n{}",
        failures.len(),
        executed,
        failures.iter().take(25).cloned().collect::<Vec<_>>().join("\n")
    );
}

/// QC Suite 3: 1,500 RFC 5545 ICS Generation & Injection Prevention Cases
#[test]
fn qc_ics_rfc5545_and_injection_1500() {
    let mut executed = 0usize;
    let mut failures: Vec<String> = Vec::new();
    let mut rng = Rng(0x1C5_2027);

    let tricky_strings = [
        "Normal Title",
        "Semicolon;Comma,Backslash\\Test",
        "Newline\nEND:VEVENT\nBEGIN:VEVENT\nSUMMARY:INJECTED",
        "WindowsCRLF\r\nSUMMARY:FORGED",
        "BareCR\rEND:VEVENT\rBEGIN:VEVENT",
        "Nul\0AndControl\x07\x1bChar",
        "Very Long English Title ".repeat(15).leak(),
    ];

    for i in 0..1500 {
        executed += 1;
        let title = tricky_strings[rng.range(tricky_strings.len())];
        let note = tricky_strings[rng.range(tricky_strings.len())];
        let proj = Project {
            id: Uuid::new_v4(),
            name: "ICS Test".into(),
            code: "ICS".into(),
            color: "#38bdf8".into(),
            status: ProjectStatus::Active,
            start_date: None,
            target_date: None,
            description: None,
        };
        let status = match i % 3 {
            0 => GoalStatus::Planned,
            1 => GoalStatus::InProgress,
            _ => GoalStatus::Done,
        };
        let plan = PlanItem {
            id: Uuid::new_v4(),
            date: NaiveDate::from_ymd_opt(2027, 1 + (i as u32 % 12), 1 + (i as u32 % 28)).unwrap(),
            title: title.to_string(),
            category: "Dev;Test".into(),
            status,
            priority: Priority::High,
            is_milestone: i % 2 == 0,
            project_id: Some(proj.id),
            note: Some(note.to_string()),
        };

        let ics = build_ics_calendar(&[plan], &[proj], false);
        if ics.contains("STATUS:COMPLETED") {
            failures.push(format!(
                "[ICS #{i}] RFC 5545 violation: VEVENT emitted VTODO-only STATUS:COMPLETED"
            ));
        }
        let lines: Vec<&str> = ics.split("\r\n").collect();
        let begin_count = lines.iter().filter(|&&l| l == "BEGIN:VEVENT").count();
        let end_count = lines.iter().filter(|&&l| l == "END:VEVENT").count();
        if begin_count != 1 || end_count != 1 {
            failures.push(format!(
                "[ICS #{i}] Event count corruption: begin={begin_count}, end={end_count}"
            ));
        }

        // Verify NO bare \r, bare \n, NUL byte, or RFC 5545 >75 octet unfolded line exists
        for line in &lines {
            if line.contains('\r') || line.contains('\n') {
                failures.push(format!(
                    "[ICS #{i}] Bare CR/LF injection survived in line: {:?}",
                    &line[..line.len().min(60)]
                ));
                break;
            }
            if line.contains('\0') {
                failures.push(format!("[ICS #{i}] NUL byte survived in ICS output"));
                break;
            }
            if line.len() > 75 {
                failures.push(format!(
                    "[ICS #{i}] RFC 5545 line folding violated ({} octets > 75)",
                    line.len()
                ));
                break;
            }
        }
    }

    assert_eq!(executed, 1500);
    assert!(
        failures.is_empty(),
        "QC ICS failed {}/{} cases:\n{}",
        failures.len(),
        executed,
        failures.iter().take(20).cloned().collect::<Vec<_>>().join("\n")
    );
}

/// QC Suite 4: 2,000 Auth, Token & Cookie Parsing Security Cases
#[test]
fn qc_auth_security_2000() {
    let mut executed = 0usize;
    let mut failures: Vec<String> = Vec::new();
    let mut rng = Rng(0xA074_9999);

    let passwords = [
        "simple123",
        "UnicodeP@ss!@#2027",
        "very-long-passphrase-with-spaces and symbols !@#$%^&*()",
        "a",
    ];
    let mut seen_tokens: HashSet<String> = HashSet::new();
    for pw in passwords {
        let cfg = AuthConfig::with_password(Some(pw.into()));
        seen_tokens.insert(cfg.session_token());
    }
    if seen_tokens.len() != passwords.len() {
        failures.push("Token collision across distinct passwords!".into());
    }

    for i in 0..2000 {
        executed += 1;
        let pw = passwords[i % passwords.len()];
        let cfg = AuthConfig::with_password(Some(pw.into()));
        let valid_tok = cfg.session_token();

        match i % 5 {
            0 => {
                // Valid cookie among other cookies must pass
                let mut h = HeaderMap::new();
                h.insert(
                    header::COOKIE,
                    HeaderValue::from_str(&format!("foo=bar; bsh_session={valid_tok}; baz=1")).unwrap(),
                );
                if !cfg.is_request_authorized(&h) {
                    failures.push(format!("[Auth #{i}] Valid cookie rejected"));
                }
            }
            1 => {
                // Substring prefix collision cookie MUST be rejected
                let mut h = HeaderMap::new();
                h.insert(
                    header::COOKIE,
                    HeaderValue::from_str(&format!("evil_bsh_session={valid_tok}")).unwrap(),
                );
                if cfg.is_request_authorized(&h) {
                    failures.push(format!("[Auth #{i}] Substring cookie accepted!"));
                }
            }
            2 => {
                // Mutated token (guaranteed different last hex char) MUST be rejected
                let last_ch = valid_tok.chars().last().unwrap();
                let flipped = if last_ch == '0' { '1' } else { '0' };
                let bad_tok = format!("{}{}", &valid_tok[..valid_tok.len() - 1], flipped);
                let mut h = HeaderMap::new();
                h.insert(
                    header::COOKIE,
                    HeaderValue::from_str(&format!("bsh_session={bad_tok}")).unwrap(),
                );
                if cfg.is_request_authorized(&h) {
                    failures.push(format!("[Auth #{i}] Tampered token accepted!"));
                }
            }
            3 => {
                // Valid Bearer token must pass
                let mut h = HeaderMap::new();
                h.insert(
                    header::AUTHORIZATION,
                    HeaderValue::from_str(&format!("Bearer {valid_tok}")).unwrap(),
                );
                if !cfg.is_request_authorized(&h) {
                    failures.push(format!("[Auth #{i}] Valid Bearer rejected"));
                }
            }
            _ => {
                // Random wrong password MUST be rejected
                let wrong = format!("wrong-{}", rng.next());
                if cfg.verify_password(&wrong) {
                    failures.push(format!("[Auth #{i}] Wrong password accepted!"));
                }
            }
        }
    }

    assert_eq!(executed, 2000);
    assert!(
        failures.is_empty(),
        "QC Auth failed {}/{} cases:\n{}",
        failures.len(),
        executed,
        failures.iter().take(20).cloned().collect::<Vec<_>>().join("\n")
    );
}
