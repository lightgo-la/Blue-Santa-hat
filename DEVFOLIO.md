# Devfolio Submission Draft — hack-mas 2026

> Event: **hack-mas** (Dec 30–31, 2026 · Hosted by **jsmyn.labs** on Devfolio)
> Theme: *Code. Create. Celebrate.*

## Project Name
**Blue Santa hat**

## Tagline
A winter-themed Rust + SQLite project & calendar studio with a 0ms natural-language Blue Hat Agent that turns your Dec 30–31 hack-mas sprint into a 2027 roadmap.

## The Problem It Solves
End-of-year hackathons generate intense creative momentum, yet most projects stall on January 1 because sprint tasks live in scattered sticky notes, chat threads, or heavyweight SaaS tools. **Blue Santa hat** unifies project portfolios, drag-and-drop Kanban boards, milestone gates, quarterly goals, and a 13-month (`Dec '26` → `2027`) calendar into a single lightweight self-hosted studio—complete with a natural-language **Blue Hat Agent** that creates, shifts, searches, and summarizes schedules without cloud lock-in.

## Challenges We Ran Into
1. **Deterministic Natural Language Parsing without Latency**: Building a fast `OnceLock`-cached bilingual (English & Korean) parser in Rust that respects word boundaries (e.g., preventing project code `"RUST"` from colliding with `"Trust"`) and Unicode case-folding (`İ`, `Ü`, `ß`).
2. **Transactional Integrity & Safe Exports**: Ensuring batch date-shifts execute atomically within SQLite transactions, and guaranteeing RFC 5545 line folding (75-octet UTF-8 boundary safe) and CRLF/control-character sanitization in `.ics` exports.
3. **Zero-Build Responsive Studio**: Crafting an Arctic Aurora glassmorphic workspace (Kanban, 13-month calendar & roadmap, and responsive agent dock/drawer/sheet) using pure HTML/CSS/JS with zero Node/bundler overhead.

## Technologies Used
- **Backend**: Rust, Axum `0.7`, Tokio, SQLite (`sqlx 0.8` WAL + versioned migrations), `chrono`, `regex`, `sha2`, `tower-http`, `reqwest`
- **Frontend**: Vanilla JavaScript (ES6+), Semantic HTML5, CSS3 Glassmorphism + HTML5 Canvas snowfall, Web Speech API
- **AI / Agent**: Deterministic `OnceLock` regex NLP pipeline + optional Hybrid LLM mode (`GEMINI_API_KEY` / `OPENAI_API_KEY`)
- **Infra & Testing**: Multi-stage Docker + `docker-compose`, RFC 5545 iCalendar export, unit + integration + 1,000-case QA + 10,000-case QC fuzz suites (`cargo test`)
