# Devfolio submission: hack-mas 2026

> Event: **hack-mas**, Dec 30–31, 2026, hosted by **jsmyn.labs** on Devfolio
> Theme: *Code. Create. Celebrate.*

## Links

- Live demo: https://lightgo-la.github.io/Blue-Santa-hat/
- Source code: https://github.com/lightgo-la/Blue-Santa-hat
- Release and Windows build: https://github.com/lightgo-la/Blue-Santa-hat/releases/tag/v0.3.0
- Demo video: https://github.com/lightgo-la/Blue-Santa-hat/releases/download/v0.3.0/blue-santa-hat-demo.mp4

## Project name

Blue Santa hat

## Tagline

A winter project and calendar studio in Rust that turns plain English into your 2027 plan.

## The problem it solves

A hackathon gives a project a burst of energy, and then January arrives. The tasks are spread over sticky notes and chat threads, and the project stops.

Blue Santa hat keeps the project going. It puts projects, a Kanban board, milestones, quarterly goals and a 13-month calendar into one workspace. You run it with sentences: "Push all March plans back 1 week" moves every March task in a single transaction, and "Recommend free weekdays in February" avoids weekends, holidays and busy days.

It is a small self-hosted Rust server with a SQLite file. The command engine works without an API key, so your plans never have to leave your machine. And because it is hack-mas, Santa's sleigh flies behind your work.

## Challenges we ran into

1. **Understanding plain English without a language model.** Early versions matched parts of words, so "highlights" set a high priority and "Mark Article 2 as done" could change Article 1. The engine now matches whole words, lets the leading verb decide the intent, requires numbers in a title to match, and refuses dates that do not exist.
2. **Keeping two engines identical.** GitHub Pages cannot run Rust, so the demo has its own JavaScript engine. At first it gave different answers from the server for 39 of 40 prompts. We rewrote it as a port of the Rust code and added a test that compares both. It checks 160 prompts and 36 API requests on every push.
3. **A realistic scene that stays out of the way.** The tree, the hearth and the sleigh are Blender renders made from CC0 assets. The sleigh is a 12-frame sprite on a canvas behind the panels. It pauses in hidden tabs, and it can be turned off.
4. **Exports that other calendars accept.** RFC 5545 lines must be folded at 75 bytes without splitting a UTF-8 character.

## Technologies used

Rust, Axum, Tokio, SQLite, sqlx, JavaScript, HTML5, CSS3, Canvas, Web Speech API, Docker, GitHub Actions, GitHub Pages, Blender, ElevenLabs Music
