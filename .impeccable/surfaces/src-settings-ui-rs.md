---
version: 1
slug: "src-settings-ui-rs"
primary_target: "src/settings_ui.rs"
related_targets: []
---

# Headroom window

Scope: `headroom.exe --settings`, opened by double-clicking the widget or "Open Headroom" in its menu; plus the widget's hover tooltip and right-click menu. Mode: Operate. Audience: Windows developers on Claude Code / Codex, mid-session, usually in a dark room beside a dark IDE. Task: see how much headroom each limit has and when it resets; tune what the taskbar shows. Window opens on Overview (usage first), customisation one rail item away. Constraints: Slint 1.19 software renderer, Segoe UI Variable, native controls only, sample numbers for Claude/Codex in the preview, unofficial line kept.

## Direction contract

THESIS: Each limit is terrain climbing toward a ceiling: usage is drawn as an elevation profile across the limit's window under a dashed 100% line, so the gap you see is the headroom. Refuses the dark dashboard of same-size metric cards with progress bars.

Approved comp: .impeccable/mocks/relief-map.html
OWN-WORLD: Relief Map in Paper, light and dark following Windows. Light: ground #F2F3EF, rail #E7EAE4, raised #FFFFFF, hairline #DCE0D9, text #17201C, accent #2F7A63, warn #9A6100, crit #C8381F. Dark: ground #121513, rail #0C0F0D, raised #191D1A, hairline #252B27, text #E8ECE8, accent #5DB898, warn #E0A33E, crit #E5533D. Accent marks selection and normal terrain; hypsometric tints warn (75%+) and crit (95%+) carry the thresholds. Faint contour lines in the page ground. Mark: Levels. Segoe UI Variable, tabular figures.

STORY: Double-click the widget, read both providers' profiles and reset clocks at a glance, see PC load, step into Taskbar to change what the strip shows, close.

FIRST VIEWPORT: 1100x720. Rail 216px: mark + Headroom, Overview, Claude Code, Codex, This PC with live values, then Taskbar, General; unofficial footer. Overview: title row with updated time and Refresh; two provider panels side by side, each limit a full-width profile row with value and reset; This PC as one ruled table row of meters; the live taskbar replica at the foot.

FORM: Relief Map, candidate 3 of 7 (assigned); seed:8e52a14d73491f98. Raises: one numeric face at three steps; selected profile full ink, others recede; tabular figures beside each profile; state changes step, no fades.

SIGNATURE: the ceiling line over a hypsometric profile, with a "now" pin and a reset flag at the window's end; the same ceiling appears in the mark, the taskbar replica and the tooltip.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
