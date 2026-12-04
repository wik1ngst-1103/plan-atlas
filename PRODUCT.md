# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

- Developers who run Claude Code across several repositories and want every change it makes to trace back to a spec they agreed to.
- Their teammates (leads, PMs, reviewers, non-developers) who need to follow what Claude and its subagents are doing in plain language, usually on the developer's own screen.

## Product Purpose

Plan Atlas keeps the specs, plans and evidence behind the work Claude Code does, on the user's machine. Work starts from a fixed spec; a requirement counts as done only when evidence shows it (commits that exist, check commands seen passing, the user's own confirmation), never on the agent's word. Success: a user can open the app and see, per project, what is planned, what is in progress, what is verified, and pick up where the last session stopped.

## Positioning

Evidence-derived requirement state. Each requirement is uncovered, planned, claimed, implemented or verified from observed evidence that Plan Atlas checks itself (git lookups, hook-observed command results), not from what the agent reports.

## Operating Context

- The web app is served locally at `127.0.0.1:7420` by a single Rust binary; the Svelte UI is compiled into it.
- Used alongside a terminal running Claude Code; often open for long sessions on a second monitor, in light or dark OS themes.
- Claude talks to it through an MCP server, a Skill and six hooks installed by `plan-atlas setup`.
- Landing site (`site/`) is static HTML on GitHub Pages; its job is install.

## Capabilities and Constraints

- Views: overview by project, plan document, task breakdown, board (drag to change status), knowledge map graph, search, feature flow, coverage, live activity, resume.
- Bilingual: English and Vietnamese everywhere (app `web/src/locales`, site `site/main.js`). Diacritics-insensitive search.
- Local-first: no telemetry, no outbound connections, listens only on 127.0.0.1.
- Binary ~9 MB, ~16 MB memory idle with 1,000 plans (stated in README).
- Web bundle size is tracked (`web/scripts/size.mjs`); fonts must be self-hosted, no CDN.

## Brand Commitments

- Name: Plan Atlas. Wordmark mark exists in `site/index.html` and `site/assets/favicon.svg`.
- Voice: plain, factual, short sentences; no hype.
- Free and open source (MIT).

## Evidence on Hand

- App screenshots with sample data: `site/assets/shots/` (light, dark, Vietnamese, phone).
- Figures stated by the project: ~9 MB binary, ~16 MB idle memory, 127.0.0.1 only, hook under 200 ms.
- Absent and never to be invented: customer logos, testimonials, user counts, stars, benchmarks beyond the above.

## Product Principles

1. Evidence over assertion: show where a state came from.
2. Readable by the whole team: plain language first, raw tool calls one click away.
3. Local and quiet: nothing leaves the machine, nothing nags.
4. One spec, many views: every screen is a different read of the same traced work.

## Accessibility & Inclusion

- Both OS color schemes supported; Vietnamese diacritics must render in every face used.
- Keyboard-operable (search, board, tabs); visible focus.
