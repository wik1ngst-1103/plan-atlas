---
name: Plan Atlas
description: Specs, plans and evidence behind Claude Code's work, read on graphite with one electric blue.
colors:
  graphite-ground: "oklch(15.5% 0.006 265)"
  graphite-panel: "oklch(18.4% 0.007 265)"
  graphite-raised: "oklch(21.6% 0.008 265)"
  ink: "oklch(95.5% 0.004 265)"
  ink-mute: "oklch(73% 0.012 265)"
  ink-faint: "oklch(60% 0.012 265)"
  hairline: "oklch(26% 0.008 265)"
  hairline-strong: "oklch(34% 0.01 265)"
  electric-blue: "oklch(71% 0.16 258)"
  electric-blue-fill: "oklch(56.5% 0.215 263)"
  electric-blue-ink: "oklch(99% 0.003 265)"
  electric-blue-soft: "oklch(71% 0.16 258 / 0.14)"
  verified-green: "oklch(77% 0.15 158)"
  verified-green-soft: "oklch(77% 0.15 158 / 0.13)"
  review-amber: "oklch(80% 0.14 72)"
  review-amber-soft: "oklch(80% 0.14 72 / 0.13)"
  run-blue: "oklch(78% 0.12 232)"
  run-blue-soft: "oklch(78% 0.12 232 / 0.13)"
  neutral-soft: "oklch(100% 0 0 / 0.06)"
  scrim: "oklch(8% 0.01 265 / 0.6)"
  site-paper: "oklch(14.5% 0.006 265)"
  site-accent-fill-hover: "oklch(62% 0.2 262)"
  site-focus: "oklch(76% 0.15 258)"
typography:
  display:
    fontFamily: "Geist, ui-sans-serif, system-ui, -apple-system, Segoe UI, sans-serif"
    fontSize: "clamp(2.5rem, 3.2vw + 1.2rem, 4.25rem)"
    fontWeight: 600
    lineHeight: 1.02
    letterSpacing: "-0.035em"
  headline:
    fontFamily: "Geist, ui-sans-serif, system-ui, sans-serif"
    fontSize: "clamp(2rem, 2.2vw + 1rem, 3.125rem)"
    fontWeight: 600
    lineHeight: 1.05
    letterSpacing: "-0.035em"
  title:
    fontFamily: "Geist, ui-sans-serif, system-ui, sans-serif"
    fontSize: "22px"
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: "-0.02em"
  title-sm:
    fontFamily: "Geist, ui-sans-serif, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 600
    lineHeight: 1.35
    letterSpacing: "-0.01em"
  body:
    fontFamily: "Geist, ui-sans-serif, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.55
    fontFeature: "'ss01', 'cv11'"
  label:
    fontFamily: "Geist, ui-sans-serif, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 500
    lineHeight: "20px"
  mono:
    fontFamily: "Geist Mono, ui-monospace, SF Mono, Menlo, Consolas, monospace"
    fontSize: "11.5px"
    fontWeight: 400
    fontFeature: "'tnum'"
rounded:
  xs: "3px"
  sm: "4px"
  md: "6px"
  lg: "8px"
  site-lg: "10px"
spacing:
  3xs: "2px"
  2xs: "4px"
  xs: "8px"
  sm: "12px"
  md: "16px"
  lg: "24px"
  xl: "40px"
  2xl: "64px"
  3xl: "96px"
  4xl: "144px"
components:
  button:
    backgroundColor: "{colors.graphite-raised}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "5px 10px"
  button-primary:
    backgroundColor: "{colors.electric-blue-fill}"
    textColor: "{colors.electric-blue-ink}"
    rounded: "{rounded.md}"
    padding: "5px 10px"
  site-button-primary:
    backgroundColor: "{colors.electric-blue-fill}"
    textColor: "{colors.electric-blue-ink}"
    rounded: "{rounded.md}"
    height: "44px"
    padding: "0 24px"
  site-button-primary-hover:
    backgroundColor: "{colors.site-accent-fill-hover}"
  status-done:
    backgroundColor: "{colors.verified-green-soft}"
    textColor: "{colors.verified-green}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
    padding: "0 8px"
  status-review:
    backgroundColor: "{colors.review-amber-soft}"
    textColor: "{colors.review-amber}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
    padding: "0 8px"
  status-in-progress:
    backgroundColor: "{colors.run-blue-soft}"
    textColor: "{colors.run-blue}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
    padding: "0 8px"
  status-todo:
    backgroundColor: "{colors.neutral-soft}"
    textColor: "{colors.ink-mute}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
    padding: "0 8px"
  chip-topic:
    backgroundColor: "{colors.electric-blue-soft}"
    textColor: "{colors.electric-blue}"
    rounded: "{rounded.sm}"
    padding: "0 7px"
  feature-card:
    backgroundColor: "{colors.graphite-panel}"
    textColor: "{colors.ink}"
    rounded: "{rounded.lg}"
    padding: "14px 16px 16px"
  feature-card-hover:
    backgroundColor: "{colors.graphite-raised}"
  table:
    backgroundColor: "{colors.graphite-panel}"
    rounded: "{rounded.md}"
  table-row:
    height: "44px"
    padding: "6px 16px"
  table-head:
    backgroundColor: "{colors.graphite-ground}"
    textColor: "{colors.ink-faint}"
    height: "36px"
  nav-item-active:
    backgroundColor: "{colors.graphite-raised}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    height: "32px"
    padding: "0 10px"
  sidebar:
    backgroundColor: "{colors.graphite-ground}"
    width: "248px"
  live-dock:
    backgroundColor: "{colors.graphite-ground}"
    width: "340px"
---

# Design System: Plan Atlas

## Overview

**Creative North Star: "The Evidence Ledger"**

Two surfaces share one world: the local web app (`web/src`, Svelte 5) and the static landing site (`site/`). Both sit on cool graphite, separate regions with 1px hairlines instead of shadows, and spend a single electric blue on selection, focus and the one primary action. State colour is semantic and scarce: green means done or verified, amber means review or a warning, run-blue means work happening now.

The app is a project-scoped workspace like an IDE: a full-height sidebar chooses the project once, and every view is that project's. Density is high and tabular; lists that grow are tables, and only features get cards. The site reads as a trace: a split hero with an HTML evidence panel, then sections on a visible 12-column grid.

Dark is primary on both. The app follows the OS into a light set (same token names, values under `prefers-color-scheme: light` in `web/src/app.css`); the site is dark only.

**Key Characteristics:**
- Graphite ground, panels one step up, raised one more; no other surface colours.
- 1px hairlines carry structure; shadows exist only on popovers and the drawer.
- One electric blue; the filled blue always carries near-white accent ink.
- Geist for all prose and headings, Geist Mono only for IDs, counts, commands and paths.
- Small, square-leaning radii (3 to 8px; 10px on the site's large panels).

## Colors

Cool graphite neutrals (hue 265) with one electric blue and three semantic state hues.

### Primary
- **Electric Blue** (electric-blue): links, focus outline (2px, offset 2px), active tab underline, active nav icon, topic chips, the wordmark's stop, caret.
- **Electric Blue Fill** (electric-blue-fill): the solid primary action (app panels' confirm buttons, site Install button), checkbox and radio accent. Its text is always **Blue Fill Ink** (electric-blue-ink).
- **Blue Wash** (electric-blue-soft): selection background, topic chip ground.

### Secondary
- **Verified Green** (verified-green, with its soft ground): done and verified only, plus the progress bar fill (done fraction).
- **Review Amber** (review-amber, with its soft ground): review status, warnings, "awaiting confirmation" flags.
- **Run Blue** (run-blue, with its soft ground): live work: in-progress status, the pulsing live dot (7px, 3px soft ring), the live-card top band.

### Neutral
- **Graphite Ground** (graphite-ground): page, sidebar, top bar, live dock, table heads. The site's ground is the one step darker **Site Paper** (site-paper).
- **Graphite Panel** (graphite-panel): cards, tables, drawer, select fields.
- **Graphite Raised** (graphite-raised): buttons, hover rows, active nav item, pressed toggles.
- **Ink / Mute / Faint** (ink, ink-mute, ink-faint): primary text; secondary text and meta lines; table heads, counts, sidebar section labels.
- **Hairline / Hairline Strong** (hairline, hairline-strong): region and row dividers; control borders and the dashed empty-state border.
- **Neutral Soft** (neutral-soft): todo status ground, type chips, inline code on the site.

### Named Rules
**The One Blue Rule.** Electric blue is the only accent. The filled blue (electric-blue-fill) always carries electric-blue-ink text; the lighter electric-blue is never a text-bearing fill.

**The Earned Green Rule.** Green appears only for done or verified. Amber is review and warnings; run-blue is live work. No state colour is used decoratively.

## Typography

**Display Font:** Geist (with ui-sans-serif, system-ui, Segoe UI)
**Body Font:** Geist
**Label/Mono Font:** Geist Mono (with ui-monospace, SF Mono, Menlo, Consolas)

**Character:** One tight grotesk for everything a person reads; a mono for everything a machine produced. Both are self-hosted woff2 with Latin, Latin Extended and Vietnamese subsets; no CDN.

### Hierarchy
- **Display** (600, clamp 2.5 to 4.25rem, 1.02, -0.035em): site hero headline only, max 13ch.
- **Headline** (600, clamp 2 to 3.125rem, 1.05, -0.035em): site section heads, max 30ch.
- **Title** (600, 22px, 1.2, -0.02em): app page title in PageHeader.
- **Title Small** (600, 15px, 1.35, -0.01em): feature card title, panel heads.
- **Body** (400, 14px app / 1rem site, 1.55): running text; leads in mute at max 68ch (app) or 52ch (site).
- **Label** (500, 12 to 13px): buttons (13px), status chips, table heads, tabs, meta lines (12.5 to 13px).
- **Mono** (400 to 500, 11.5 to 12px, tabular figures): IDs, counts, SHAs, commands, paths, the EN/VI toggle.

### Named Rules
**The Machine Text Rule.** Geist Mono is only for IDs, counts, commands and paths. Prose, labels and headings are never mono.

**The No Eyebrow Rule.** No small label sits above a title. A page's kind goes inline at the start of the meta line under the title; a feature's number goes inline before its title.

## Layout

**App shell** (`App.svelte`): a grid of a 248px sidebar spanning full height, a 52px top bar, and main. At 1280px and wider an open live dock adds a 340px right column. At 900px and below everything stacks into one column, the sidebar's nav becomes a horizontal scroller and the projects list hides.

- **Sidebar:** wordmark, project switcher, the scope's views (32px rows), the projects list with colour swatches and mono counts, then import and the EN/VI toggle at the foot above a hairline.
- **Top bar:** breadcrumbs (flex), search (min(340px, 34vw)), live toggle.
- **Page frame:** `.page` is max 1200px, padding 32px 40px 64px (20px 16px 48px on phones). PageHeader opens it: title, meta line, actions right, tabs on the bottom hairline, 28px below. Board and the feature flow tab drop the max width (`.wide`).
- **Tables** reflow with container queries: ID column hides under 860px, topics and project under 700px, state under 480px.

**Site:** container 1240px, 48px gutter (24px under 60rem, 16px under 40rem), 12-column grid with 24px column gap, 128px between sections (96px, 72px on smaller screens). The hero splits columns 1 to 6 (headline, lead, actions) and 7 to 12 (evidence trace).

## Elevation & Depth

Flat by default. Depth is tonal (ground, panel, raised) and structural (1px hairlines). One shadow token exists and it always includes a 1px hairline ring.

### Shadow Vocabulary
- **Overlay** (`box-shadow: 0 24px 64px -16px oklch(4% 0.01 265 / 0.7), 0 0 0 1px var(--line)`; light: `0 20px 48px -16px oklch(20% 0.02 265 / 0.22), 0 0 0 1px var(--line)`): the drawer, project switcher menu, search results, table-of-contents menu, plan page popover. Nothing else.

### Named Rules
**The Hairline Rule.** Regions, rows and cards are separated by 1px hairlines, never by shadows. A shadow means the thing floats above the page: a popover or the drawer.

## Shapes

Square-leaning corners: 3px on dots and toggle cells, 4px on chips, nav items and status chips, 6px on buttons, inputs and tables, 8px on cards and empty states, 10px on the site's trace panel. Status markers are 6px squares with a 2px radius (todo is the outline only); project swatches are 8px squares. Circles are reserved for live dots and StateMark progress marks.

## Components

### Buttons
- **Shape:** gently squared (6px).
- **Default:** raised graphite, 1px strong hairline border, ink text, 13px/500, padding 5px 10px; hover lifts the border to faint; active drops to the hairline colour; disabled at 50% opacity.
- **Primary:** electric-blue-fill ground and border, electric-blue-ink text. On the site 44px tall, 24px side padding, hover to site-accent-fill-hover.
- **Ghost:** no border or background (sidebar import, dock close), faint to ink on hover.

### Chips
- **Status** (`.status`): 20px line, 12px/500, 4px radius, soft state ground with the state colour as text and a 6px square marker in currentColor. `.plain` drops the marker.
- **Topic** (`.chip`): blue wash with electric-blue text; hover adds a 1px inset ring. Tech topics use a green tint, type topics the neutral soft.
- **Badge:** transparent, 1px strong hairline, 11.5px mute text (for example "No spec", "small").

### Cards / Containers
- **Feature card** (`.plan-card`, used only for features): panel ground, 1px hairline, 8px radius, 14px 16px 16px padding, 8px internal gap; hover to raised with a strong hairline. A live card mixes run-blue into its border and carries a 2px run-blue-soft band on top.
- **Empty state:** 1px dashed strong hairline, 8px radius, mute text.

### Tables
- Panel ground inside a 1px hairline and 6px radius; 36px head on the graphite ground in faint 12px/500; 44px rows split by hairlines, padding 6px 16px. Row hover is raised; keyboard focus is a 2px inset electric-blue edge. IDs and counts are mono, faint or mute, tabular. Progress is a 4px bar (hairline track, green fill) beside a mono count.

### Navigation
- **Sidebar item:** 32px, 4px radius, mute 500 text with a faint 16px icon; hover panel ground; active raised with ink text and an electric-blue icon. Counts sit right in mono.
- **Tabs (PageHeader):** 36px, mute 500; active is ink with a 2px electric-blue underline on the header's hairline; counts in mono faint.
- **Language toggle:** hairline-bordered pair, mono 11.5px cells, the pressed cell on raised.

### Status Marks
StateMark draws progress as a 12-unit SVG: empty, half, three-quarters and full circles (1.4 stroke), a check (1.8 stroke), a dashed circle for skipped. Colour comes from currentColor.

### Icons
Icon.svelte: 24-unit line icons, stroke 1.8, currentColor, 16px default.

### Live Dock
340px right column on the graphite ground behind a left hairline; 52px head matching the top bar; content boxes are panel-on-hairline at 6px radius.

### Evidence Trace (site signature)
An HTML figure on panel ground, 1px strong hairline, 10px radius: a mono feature ID and title bar, then one row per requirement (mono FR ID in electric blue, text, state chip) with its evidence in mono code pills (commit SHA, check command), labelled as sample.

## Do's and Don'ts

### Do:
- **Do** start new app screens with PageHeader inside `.page`.
- **Do** put lists that grow (projects, plans, tasks) in hairline tables; keep cards for features.
- **Do** use electric-blue-fill with electric-blue-ink for the single primary action in a view.
- **Do** keep green for done/verified, amber for review and warnings, run-blue for live work.
- **Do** separate regions with 1px hairlines; reserve the overlay shadow for popovers and the drawer.
- **Do** set IDs, counts, commands and paths in Geist Mono with tabular figures.
- **Do** let canvas views (Board, the feature flow tab, the knowledge map) drop the 1200px max width with `.wide`; text and table pages keep it.
- **Do** use Icon.svelte line icons (stroke 1.8) and StateMark for drawn progress.

### Don't:
- **Don't** add a second accent hue, or put text on the lighter electric-blue as a fill.
- **Don't** use green, amber or run-blue decoratively.
- **Don't** put shadows on cards, tables, buttons or the sidebar.
- **Don't** set prose, labels or headings in mono.
- **Don't** put an eyebrow or kicker label above a title.
- **Don't** use emoji or Unicode glyphs as icons. Exceptions are strings asserted by existing tests: LiveNest "◐", TaskPanel status buttons, "📄 Plan · {project}" in locales, and backend step icons.
- **Don't** add a light theme to the site; it is dark only.
