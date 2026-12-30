use crate::calendar::korean_holidays_2027;
use crate::models::{GoalStatus, PlanItem, Project};
use chrono::{Duration, Utc};
use std::collections::HashMap;
use uuid::Uuid;

fn escape_ics(input: &str) -> String {
    // Normalize CRLF and bare CR to LF first, then strip unsafe control chars (NUL, BEL, ESC, DEL)
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(normalized.len());
    for ch in normalized.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 && c != '\t' => {} // strip NUL and C0 control chars
            '\x7f' => {}                               // strip DEL
            c => out.push(c),
        }
    }
    out
}

/// RFC 5545 §3.1 Line Folding: max 75 UTF-8 octets per line, continuation lines begin with a single space,
/// never splitting a multi-byte UTF-8 character boundary.
fn push_ics_line(out: &mut String, line: &str) {
    const MAX_OCTETS: usize = 75;
    if line.len() <= MAX_OCTETS {
        out.push_str(line);
        out.push_str("\r\n");
        return;
    }

    let mut current = String::new();
    let mut limit = MAX_OCTETS;
    for ch in line.chars() {
        let ch_len = ch.len_utf8();
        if !current.is_empty() && current.len() + ch_len > limit {
            out.push_str(&current);
            out.push_str("\r\n");
            current.clear();
            current.push(' ');
            limit = MAX_OCTETS;
        }
        current.push(ch);
    }
    if !current.is_empty() {
        out.push_str(&current);
        out.push_str("\r\n");
    }
}

/// Generate RFC 5545 standard UTF-8 iCalendar (.ics)
pub fn build_ics_calendar(
    plans: &[PlanItem],
    projects: &[Project],
    include_holidays: bool,
) -> String {
    let proj_map: HashMap<Uuid, &Project> = projects.iter().map(|p| (p.id, p)).collect();
    let dtstamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();

    let mut out = String::new();
    push_ics_line(&mut out, "BEGIN:VCALENDAR");
    push_ics_line(&mut out, "VERSION:2.0");
    push_ics_line(&mut out, "PRODID:-//Blue Santa hat//hack-mas 2026 & 2027 Project Planner//EN");
    push_ics_line(&mut out, "CALSCALE:GREGORIAN");
    push_ics_line(&mut out, "METHOD:PUBLISH");
    push_ics_line(&mut out, "X-WR-CALNAME:Blue Santa hat (hack-mas 2026-2027)");
    push_ics_line(&mut out, "X-WR-TIMEZONE:Asia/Seoul");

    for plan in plans {
        let dt_start = plan.date.format("%Y%m%d").to_string();
        let dt_end = (plan.date + Duration::days(1)).format("%Y%m%d").to_string();
        let proj_prefix = plan
            .project_id
            .and_then(|pid| proj_map.get(&pid))
            .map(|p| format!("[{}] ", p.code))
            .unwrap_or_default();
        let star = if plan.is_milestone { "★ " } else { "" };
        let summary = format!("{}{}{}", star, proj_prefix, plan.title);

        let mut desc_parts = vec![
            format!("Category: {}", plan.category),
            format!("Priority: {:?}", plan.priority),
            format!(
                "Status: {}",
                match plan.status {
                    GoalStatus::Planned => "Planned",
                    GoalStatus::InProgress => "In Progress",
                    GoalStatus::Done => "Done",
                }
            ),
        ];
        if let Some(pid) = plan.project_id {
            if let Some(p) = proj_map.get(&pid) {
                desc_parts.push(format!("Project: {} ({})", p.name, p.code));
            }
        }
        if let Some(note) = &plan.note {
            desc_parts.push(format!("Note: {}", note));
        }

        push_ics_line(&mut out, "BEGIN:VEVENT");
        push_ics_line(&mut out, &format!("UID:{}@blue-santa-hat.local", plan.id));
        push_ics_line(&mut out, &format!("DTSTAMP:{}", dtstamp));
        push_ics_line(&mut out, &format!("DTSTART;VALUE=DATE:{}", dt_start));
        push_ics_line(&mut out, &format!("DTEND;VALUE=DATE:{}", dt_end));
        push_ics_line(&mut out, &format!("SUMMARY:{}", escape_ics(&summary)));
        push_ics_line(
            &mut out,
            &format!("DESCRIPTION:{}", escape_ics(&desc_parts.join("\n"))),
        );
        // RFC 5545 §3.8.1.11: VEVENT STATUS allows only TENTATIVE, CONFIRMED, or CANCELLED
        // (COMPLETED is VTODO-only; completion state is preserved in DESCRIPTION above).
        push_ics_line(&mut out, "STATUS:CONFIRMED");
        push_ics_line(
            &mut out,
            &format!("CATEGORIES:{}", escape_ics(&plan.category)),
        );
        push_ics_line(&mut out, "END:VEVENT");
    }

    if include_holidays {
        for h in korean_holidays_2027() {
            let dt_start = h.date.format("%Y%m%d").to_string();
            let dt_end = (h.date + Duration::days(1)).format("%Y%m%d").to_string();
            push_ics_line(&mut out, "BEGIN:VEVENT");
            push_ics_line(
                &mut out,
                &format!("UID:kr-holiday-{}@blue-santa-hat.local", dt_start),
            );
            push_ics_line(&mut out, &format!("DTSTAMP:{}", dtstamp));
            push_ics_line(&mut out, &format!("DTSTART;VALUE=DATE:{}", dt_start));
            push_ics_line(&mut out, &format!("DTEND;VALUE=DATE:{}", dt_end));
            push_ics_line(
                &mut out,
                &format!("SUMMARY:{}", escape_ics(&format!("KR {}", h.name))),
            );
            push_ics_line(&mut out, "CATEGORIES:Holiday");
            push_ics_line(&mut out, "TRANSP:TRANSPARENT");
            push_ics_line(&mut out, "END:VEVENT");
        }
    }

    push_ics_line(&mut out, "END:VCALENDAR");
    out
}
