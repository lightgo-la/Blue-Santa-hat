# Blue Santa hat (`hack-mas 2026` · Devfolio)

> **Code. Create. Celebrate.** — Built for **[hack-mas](https://devfolio.co)** (Dec 30–31, 2026 · Presented by **jsmyn.labs**).

**Blue Santa hat** is a self-hosted, full-stack **project & calendar studio** written in **Rust (`Axum` + `SQLite` via `sqlx`)** with a zero-build glassmorphic frontend and **Blue Hat Agent** — a 0ms deterministic natural-language assistant (with optional Gemini / OpenAI hybrid LLM fallback) that bridges your **Dec 30–31, 2026 `hack-mas` build sprint** straight into a full **2027 roadmap**.

- **Interactive Static Demo (GitHub Pages)**: https://lightgo-la.github.io/Blue-Santa-hat/ *(runs in-browser via `localStorage` fallback for instant judging)*

---

## Screenshots

### Project Portfolio, Telemetry & Blue Hat Agent
![Project Portfolio and Blue Hat Agent](docs/screenshots/projects-hub.png)

### Interactive 13-Month Calendar (`Dec '26` → `Dec 2027`)
![Interactive Calendar View](docs/screenshots/calendar-view.png)

### Annual Roadmap & Milestone Tracker
![Annual Roadmap and Key Milestone Tracker](docs/screenshots/roadmap-goals.png)

---

## Key Features

- **hack-mas '26 → 2027 Continuity**
  - Dedicated **Dec '26** calendar & timeline slot alongside all 12 months of **2027** (`/api/calendar/2026/12` and `/api/calendar/2027/:month`), plus backward-compatible `/api/2027/*` endpoints.
  - Seeded **hack-mas 2026 Sprint (`HACK`)** project bridging end-of-year hackathon milestones into 2027 deliverables.
- **Blue Hat Agent (Bilingual EN/KO Natural Language Assist)**
  - `OnceLock`-cached deterministic regex engine for instant local execution + optional **Hybrid LLM mode (`GEMINI_API_KEY` / `OPENAI_API_KEY`)**.
  - Persistent SQLite chat history (`GET/DELETE /api/agent/history`), spotlight command bar (`Ctrl+K`), responsive dock / drawer / bottom sheet, and Web Speech voice input.
  - Example commands:
    - Single & milestone tasks: `"Add milestone Final Review for BSH on March 15"`
    - Recurring tasks: `"Add weekly standup 4 times for BSH starting Jan 5"`
    - Transactional batch date shift: `"Push all March plans back 1 week"`
    - Keyword search: `"Search: Demo"`
    - Open weekday finder & briefings: `"Recommend free weekdays in February"`, `"Briefing on all projects"`
- **Project Hub, Kanban & Annual Roadmap**
  - Single-query aggregate project portfolio with SVG progress rings and milestone gate indicators.
  - HTML5 drag-and-drop **Kanban board** (`Planned`, `InProgress`, `Done`), live filtering, and inline quick-add.
  - **13-month Roadmap** (`Dec '26` + `Q1–Q4 2027`), Key Milestone Tracker, and interactive Quarterly/Annual KPI Goals.
- **Portability, Security & Self-Hosting**
  - **RFC 5545 `.ics` calendar export** (standard iCalendar format supported by major calendar apps) and **full JSON backup/restore**.
  - Optional `APP_PASSWORD` lock screen with PBKDF-stretched verification, HMAC-signed `HttpOnly` cookies, token revocation on logout, and login rate limiting.
  - `ALLOWED_ORIGINS` CORS configuration, `/api/health`, graceful shutdown, multi-stage `Dockerfile`, and `docker-compose.yml`.

---

## Local Development

```powershell
cargo run
```

Open `http://127.0.0.1:3000` in your browser.

To run the full automated test suite (unit tests, integration tests, QA & QC fuzz/property suites):

```powershell
cargo test
```

---

## Docker / NAS Self-Hosting

```powershell
docker compose up -d --build
```

See [.env.example](.env.example) for environment variable configuration (`HOST`, `PORT`, `DATABASE_URL`, `APP_PASSWORD`, `APP_SESSION_SECRET`, `COOKIE_SECURE`, `ALLOWED_ORIGINS`, `GEMINI_API_KEY`, `OPENAI_API_KEY`).

---

## License & Open-Source Compliance

Distributed under the **[Apache License, Version 2.0](LICENSE)**. See [NOTICE](NOTICE) for third-party open-source and asset attributions. All Rust crate dependencies are verified permissive open-source (`MIT` / `Apache-2.0` / `BSD` / `ISC` / `Unicode-3.0`), and all icons and UI graphics are original vector works.
