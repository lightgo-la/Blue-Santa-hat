# Blue Santa hat

A winter project and calendar studio, written in Rust. You type what you want in plain English, and the **Blue Hat Agent** schedules, moves, finds and summarises it. It covers December 2026 and all of 2027, so a hackathon sprint can turn into a plan for the year.

Built for **hack-mas 2026** (Dec 30–31, 2026, presented by **jsmyn.labs** on Devfolio).

**[Open the live demo](https://lightgo-la.github.io/Blue-Santa-hat/)**. It runs entirely in your browser and needs no sign-up. Or watch the [two-minute demo video](https://github.com/lightgo-la/Blue-Santa-hat/releases/download/v0.3.0/blue-santa-hat-demo.mp4).

![Project hub with the winter scene](docs/screenshots/projects-hub.jpg)

| Calendar | Roadmap and goals |
| --- | --- |
| ![Calendar](docs/screenshots/calendar-view.jpg) | ![Roadmap](docs/screenshots/roadmap-goals.jpg) |

## What it does

**Plain-English commands.** Press `Ctrl+K` and type. The rule-based engine runs locally, so it needs no API key and sends nothing to a third party.

| You type | It does |
| --- | --- |
| `Add milestone Final Review for BSH on March 15` | Creates the milestone and opens that date |
| `Add weekly standup 4 times for BSH starting Jan 5` | Creates four recurring tasks |
| `Push all March plans back 1 week` | Moves every March task in one transaction |
| `Recommend free weekdays in February` | Skips weekends, holidays and busy days |
| `Mark Article 2 as done` | Finds the task by name and updates it |
| `Briefing on all projects` | Summarises progress and the next milestones |

Commands are in English. You can set `GEMINI_API_KEY` or `OPENAI_API_KEY` to have a language model answer the prompts that the rules do not cover.

**Projects.** Progress rings, milestone gates, a drag-and-drop Kanban board, quick add and live filtering.

**Calendar and roadmap.** Thirteen months, Korean public holidays, project due dates, a yearly timeline, and quarterly goals with sliders.

**Your data stays yours.** Everything is in one SQLite file. Export an RFC 5545 `.ics` calendar or a full JSON backup, and restore it later. An optional password locks the workspace.

**A winter scene.** Santa's sleigh crosses the sky behind your work, led by Rudolph. The tree lights twinkle and the hearth burns. Music starts with your first click. The settings menu can turn off the sleigh, the snow and the music, and `prefers-reduced-motion` is respected.

## Run it

```bash
cargo run
```

Then open <http://127.0.0.1:3000>. Or use Docker:

```bash
docker compose up -d --build
```

A Windows build is attached to every [release](https://github.com/lightgo-la/Blue-Santa-hat/releases). `render.yaml` deploys to Render.

All settings are described in [.env.example](.env.example). Set `APP_PASSWORD` before you expose the server to the internet.

## Tests

```bash
cargo test
```

This runs the unit and API tests, a 1,000-case scenario suite and a 10,000-case fuzz suite.

The browser demo is a JavaScript port of the server. `tools/demo-parity.mjs` sends the same 160 prompts and 36 API requests to both and fails if any answer differs. CI runs it on every push. It replaces the data of the server it talks to, so point it at a throwaway database:

```bash
DATABASE_URL=sqlite://parity.db PORT=3987 cargo run
node tools/demo-parity.mjs http://127.0.0.1:3987
```

## How it is built

| Part | Technology |
| --- | --- |
| Server | Rust, Axum 0.7, Tokio, SQLite through `sqlx` 0.8 with versioned migrations |
| Agent | Cached regular expressions, with an optional Gemini or OpenAI fallback |
| Frontend | Plain HTML, CSS and JavaScript, with no build step |
| Scene | Blender renders from CC0 assets, see [tools/scene](tools/scene) |
| Delivery | Docker, GHCR image, GitHub Actions, GitHub Pages demo |

## License

[Apache License 2.0](LICENSE). The background music and the CC0 sources of the scene are described in [NOTICE](NOTICE).
