---
name: Headroom
description: Claude Code and Codex usage limits, plus RAM, CPU and drives, in the Windows 11 taskbar. Window design system (Slint, Relief Map in Paper, light and dark following Windows).
colors:
  ground-light: "#F2F3EF"
  ground-dark: "#121513"
  rail-light: "#E7EAE4"
  rail-dark: "#0C0F0D"
  raised-light: "#FFFFFF"
  raised-dark: "#191D1A"
  lit-light: "#EAEEE8"
  lit-dark: "#1F2420"
  hair-light: "#DCE0D9"
  hair-dark: "#252B27"
  edge-light: "#C6CCC3"
  edge-dark: "#37403A"
  ink-light: "#17201C"
  ink-dark: "#E8ECE8"
  soft-light: "#3D4A44"
  soft-dark: "#BCC5BF"
  muted-light: "#5F6D66"
  muted-dark: "#8E9A93"
  faint-light: "#6E7A74"
  faint-dark: "#7C8882"
  moss: "#2F7A63"
  mint: "#5DB898"
  on-accent-light: "#FFFFFF"
  on-accent-dark: "#121513"
  warn-light: "#9A6100"
  amber: "#E0A33E"
  crit-light: "#C8381F"
  crit-dark: "#E5533D"
  contour-light: "#E3E7E0"
  contour-dark: "#1A201C"
  wash-light: "#0000000A"
  wash-dark: "#FFFFFF0A"
  clay: "#D97757"
  mark-edge: "#2C3530"
  mark-moss: "#3E8A70"
  taskbar-light: "#EEEEEE"
  taskbar-dark: "#202020"
typography:
  page-title:
    fontFamily: "Segoe UI Variable Display, Segoe UI, sans-serif"
    fontSize: "24px"
    fontWeight: 600
  figure-large:
    fontFamily: "Segoe UI Variable Display, Segoe UI, sans-serif"
    fontSize: "28px"
    fontWeight: 600
  figure:
    fontFamily: "Segoe UI Variable Display, Segoe UI, sans-serif"
    fontSize: "26px"
    fontWeight: 600
  figure-small:
    fontFamily: "Segoe UI Variable Display, Segoe UI, sans-serif"
    fontSize: "22px"
    fontWeight: 600
  wordmark:
    fontFamily: "Segoe UI Variable Display, Segoe UI, sans-serif"
    fontSize: "15px"
    fontWeight: 600
  title:
    fontFamily: "Segoe UI Variable Text, Segoe UI, sans-serif"
    fontSize: "14px"
    fontWeight: 600
  heading:
    fontFamily: "Segoe UI Variable Text, Segoe UI, sans-serif"
    fontSize: "13px"
    fontWeight: 600
  body:
    fontFamily: "Segoe UI Variable Text, Segoe UI, sans-serif"
    fontSize: "13px"
    fontWeight: 400
  control:
    fontFamily: "Segoe UI Variable Text, Segoe UI, sans-serif"
    fontSize: "12px"
    fontWeight: 400
  caption:
    fontFamily: "Segoe UI Variable Text, Segoe UI, sans-serif"
    fontSize: "11px"
    fontWeight: 400
rounded:
  check: "3px"
  segment: "5px"
  control: "6px"
  segmented: "7px"
  tile: "8px"
  panel: "10px"
  pill: "10px"
spacing:
  hairline-gap: "2px"
  tight: "8px"
  rail-pad: "10px"
  stack: "14px"
  panel-gap: "16px"
  row-inset: "18px"
  row-gap: "20px"
  page-x: "32px"
components:
  button:
    backgroundColor: "{colors.raised-dark}"
    textColor: "{colors.ink-dark}"
    typography: "{typography.control}"
    rounded: "{rounded.control}"
    padding: "0 12px 0 10px"
    height: "30px"
  button-hover:
    backgroundColor: "{colors.lit-dark}"
  button-ghost:
    textColor: "{colors.ink-dark}"
    typography: "{typography.control}"
    rounded: "{rounded.control}"
    padding: "0 12px 0 10px"
    height: "30px"
  rail-item:
    textColor: "{colors.soft-dark}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    padding: "0 10px"
    height: "36px"
  rail-item-selected:
    backgroundColor: "{colors.raised-dark}"
    textColor: "{colors.ink-dark}"
    rounded: "{rounded.control}"
  toggle-off:
    backgroundColor: "{colors.hair-dark}"
    rounded: "{rounded.pill}"
    width: "40px"
    height: "20px"
  toggle-on:
    backgroundColor: "{colors.mint}"
    rounded: "{rounded.pill}"
    width: "40px"
    height: "20px"
  segmented:
    backgroundColor: "{colors.rail-dark}"
    textColor: "{colors.muted-dark}"
    typography: "{typography.control}"
    rounded: "{rounded.segmented}"
    padding: "2px"
    height: "32px"
  segmented-option-picked:
    backgroundColor: "{colors.raised-dark}"
    textColor: "{colors.ink-dark}"
    rounded: "{rounded.segment}"
  check:
    textColor: "{colors.muted-dark}"
    typography: "{typography.control}"
    rounded: "{rounded.control}"
    padding: "0 12px 0 8px"
    height: "32px"
  check-on:
    backgroundColor: "{colors.raised-dark}"
    textColor: "{colors.ink-dark}"
  style-tile:
    backgroundColor: "{colors.raised-dark}"
    textColor: "{colors.ink-dark}"
    typography: "{typography.control}"
    rounded: "{rounded.tile}"
    padding: "8px 8px 10px 8px"
  style-tile-selected:
    backgroundColor: "{colors.lit-dark}"
  panel:
    backgroundColor: "{colors.raised-dark}"
    rounded: "{rounded.panel}"
  setting-row:
    textColor: "{colors.ink-dark}"
    typography: "{typography.body}"
    padding: "8px 14px 8px 18px"
    height: "52px"
  limit-row:
    typography: "{typography.figure}"
    padding: "16px 18px 14px 18px"
    height: "96px"
---

# Design System: Headroom

## Overview

**Creative North Star: "The Relief Map"**

Every limit is terrain climbing toward a ceiling. Usage is drawn as an elevation profile across the limit's own window (5 hours, 7 days, 30 minutes for RAM and CPU) under a dashed 100% line, so the empty band you see between the terrain and the ceiling is the headroom. The window is a paper map of that terrain: a quiet green-grey ground with faint contour rings in the top-right corner, framed white (or deep green-black) panels laid on it, and figures set large beside each profile. It refuses the dark dashboard of same-size metric cards with progress bars.

The palette is Paper, in a light and a dark pair that follow Windows (`Theme.dark`, set from the system theme; the title bar is painted to match the rail). One accent, moss on light and mint on dark, marks selection, "on" and normal terrain. Amber and red are hypsometric tints, not decoration: they appear only where a value has crossed 75% or 95%. Claude's clay appears only on Claude's own mark.

Density is a desktop tool's: 13px body, 52px setting rows, 96px limit rows, 10px panel corners, one family (Segoe UI Variable, Display cut for titles and figures). Depth is tonal: ground, rail and raised are separate steps of the same green-grey, divided by 1px hairlines. There are no shadows.

**Key Characteristics:**
- Limits drawn as profiles under a dashed ceiling, with a "now" pin and a reset flag.
- Paper palette in light and dark pairs; one accent; amber and red only as thresholds.
- Flat tonal layers (ground, rail, raised, lit) split by hairlines.
- Large Display-cut figures beside each profile, coloured by level.
- A 216px rail with live values; content pages scroll beside it.

## Colors

A cool, slightly green paper in two lights, one moss/mint accent, and the hypsometric pair (amber, red) held back for thresholds. Every role has a light and a dark value; the frontmatter lists both, suffixed `-light` / `-dark` (moss is the light accent, mint the dark).

### Primary
- **Moss** (#2F7A63, light) / **Mint** (#5DB898, dark): selection and "on". The rail's 2px selection bar, a toggle's track, a ticked check, a selected style tile's border, the keyboard focus ring, and normal-level terrain (stroke at full, fill a gradient from 34% to 6% alpha). On-accent ink is white on light, #121513 on dark.

### Secondary
- **Amber** (#E0A33E dark) / **Burnt Amber** (#9A6100 light): warn, 75% and above. Figures, rail values and meter fills at level 1; the band of terrain between 75% and 95% (fill 30% alpha); the faint 75% contour line in every graph (28% alpha).
- **Signal Red** (#E5533D dark / #C8381F light): crit, 95% and above. Same roles at level 2; the terrain band above 95% (fill 35% alpha).

### Tertiary
- **Clay** (#D97757): Claude's asterisk mark, in the rail, the provider header and the page head. Never a Headroom colour.

### Neutral
- **Ground** (#F2F3EF / #121513): the page behind the content.
- **Rail** (#E7EAE4 / #0C0F0D): the navigation rail, the title bar, a segmented control's well, the Taskbar page's preview deck.
- **Raised** (#FFFFFF / #191D1A): panels, groups, the selected rail item, a picked segment, a ticked check.
- **Lit** (#EAEEE8 / #1F2420): hover on buttons, checks and tiles; the selected style tile; the section row being edited.
- **Wash** (#0000000A / #FFFFFF0A): hover on transparent things (rail items, segments, icon buttons, section rows).
- **Hairline** (#DCE0D9 / #252B27): panel borders, row dividers, a toggle's off track, the bottom and 50/75% grid lines of a graph.
- **Edge** (#C6CCC3 / #37403A): borders on controls that can be pressed (button, picked segment, ticked check, toggle off).
- **Ink** (#17201C / #E8ECE8): primary text, level-0 figures, the ceiling line (55% alpha), the pin (stem 30%, ring full).
- **Soft** (#3D4A44 / #BCC5BF): unselected rail labels, row names in limit rows, meter names, glyph strokes.
- **Muted** (#5F6D66 / #8E9A93): notes, reset times, unpicked segments, links at rest.
- **Faint** (#6E7A74 / #7C8882): the reset flag and its post, no-data figures (level -1), unticked check boxes, hidden sections.
- **Contour** (#E3E7E0 / #1A201C): the contour rings in the page ground; nothing else.
- **Taskbar** (#EEEEEE / #202020): the bar behind the taskbar replica and style-tile renders, matching Windows' own taskbar.

### Named Rules
**The Threshold Rule.** Amber and red mean a value crossed 75% or 95%, nowhere else. `Levels.color(level)` decides the colour of every figure: ink at level 0, warn at 1, crit at 2, faint when there is no number.

**The One Accent Rule.** Moss/mint is the only hue for selection, focus and "on". A second accent for selection is drift.

**The Borrowed Marks Rule.** Clay and the OpenAI mark identify sections; they never colour Headroom's chrome.

## Typography

**Display Font:** Segoe UI Variable Display (with Segoe UI)
**Body Font:** Segoe UI Variable Text (with Segoe UI), the window's default
**Label/Mono Font:** none

**Character:** One Windows family in two optical cuts: the Display cut for page titles, the wordmark and figures; the Text cut for everything you read in a row.

### Hierarchy
- **Page title** (600, 24px, Display): the page head, one per page.
- **Figure large** (600, 28px, Display): a limit's value on a provider or This PC page.
- **Figure** (600, 26px, Display): a limit's value in an Overview row.
- **Figure small** (600, 22px, Display): a meter's value in the This PC strip, with its unit at 12px muted beside it.
- **Wordmark** (600, 15px, Display): "Headroom" beside the mark at the rail's head.
- **Title** (600, 14px): provider name in a panel header; a limit's name on its page.
- **Heading** (600, 13px): group titles, section headings between blocks, section names in the Taskbar list.
- **Body** (400, 13px): row labels and rail labels (600 when selected).
- **Control** (400, 12px): buttons, links, segments (600 when picked), checks, rail values, reset lines, page subtitles.
- **Caption** (400, 11px): notes under row labels, graph axes, reset times in rows, the unofficial line.

### Named Rules
**The Three Figures Rule.** Figures step 22 / 26 / 28, all Display 600, and carry their level colour. No other text is set this large except the 24px page title.

## Layout

A fixed 216px rail on the left (rail colour, 10px padding, 16px top, items 2px apart, an 18px gap under the mark, a 21px slot holding an inset hairline between the usage pages and the settings pages, the unofficial line pinned to the foot), a 1px hairline, then a scrolling content column with 32px side padding, 26px top, 28px bottom, and 14px between blocks. Panels that sit side by side (the two providers on Overview) are 16px apart, as are stacked account panels. Preferred window size is 1100 x 760, minimum 920 x 600.

Inside a panel, rows inset their content 18px from the left. Setting rows are at least 52px with 20px between label and control; limit rows are 96px, laid out as a 66px name column, the profile stretching, and a 104px right-aligned figure column, 16px apart. Big limits put the heading line over a 120px profile and a time axis. The This PC strip is one panel split into equal meter cells by vertical hairlines.

The contour rings are a 620px path anchored 470px in from the right edge and 170px above the top of the content area, clipped by it, stroked 1px in the contour colour. They sit behind the scroll view and never move with it.

## Elevation & Depth

Flat. Depth is three tonal steps (rail below ground below raised) and 1px hairlines; hover adds lit or wash. There are no shadows anywhere, and the title bar is tinted to the rail so the window reads as one surface.

### Named Rules
**The Paper Rule.** Panels lie on the ground; they do not float. Separate with a hairline or a tonal step, never a shadow.

## Shapes

Gently rounded rectangles, the radius growing with the size of the thing: 3px check box, 5px segment and tile art, 6px buttons, checks, rail items and icon buttons, 7px segmented well, 8px style tile, 10px panels, groups, the replica and the preview deck. Toggles are full pills (10px on a 20px track, 6px knob). Lines are 1px; graph strokes are 1.5px with round joins; glyphs are Lucide paths at 1.6px with round caps. The reset flag is a small notched pennant (9 x 8) on a 1px post; the "now" pin is an 8px ring on a 1px stem.

## Components

### Buttons
Quiet: glyph and words in a hairline frame.
- **Shape:** 6px radius, 30px tall, padding 10px left / 12px right, 7px between a 14px glyph and the label.
- **Default:** raised fill, 1px edge border, 12px ink label.
- **Ghost:** no fill, no border (Refresh on Overview).
- **Hover:** lit fill. **Focus:** every pressable draws a 2px accent ring 3px outside its shape, radius +3px.
- **Link:** 12px text, muted at rest, ink on hover (Details, Customize).

### Toggle
- 40 x 20 pill. Off: hairline track (edge on hover), edge border, soft 12px knob at 4px. On: accent track and border, on-accent knob at the far end. The knob slides 120ms ease-out.

### Segmented control
- A 32px rail-coloured well, 7px radius, 1px hairline border, 2px padding and gap. Options stretch equally (min 52px), 5px radius. Picked: raised fill, 1px edge, ink 600; others muted 400, wash on hover. Optional 14px drawn marks before the word, accent when picked.

### Check
- 32px, 6px radius. Ticked: raised fill, edge border, a 15px accent box with an on-accent tick, ink label. Unticked: transparent with a hairline border, a 1.5px faint box outline, muted label. Lit on hover. Detail joins the label with "  ·  ".

### Panels and groups
- 10px radius, raised fill, 1px hairline border, no padding of their own. A group title is a 42px strip with 13px/600 text at 18px and a hairline under it. Rows divide with a hairline at their top (except the first).

### Navigation
- **Rail item:** 36px, 6px radius, 10px padding, 11px between a 16px icon and the label. Rest: transparent, soft label. Hover: wash. Selected: raised fill, ink 600 label, and a 2px accent bar inset 10px top and bottom on the left edge. Usage items carry their live value at 12px on the right, coloured by level (muted at level 0).
- The Taskbar page's section list repeats the pattern: lit fill and a 2px accent bar for the section being edited, a toggle at the right.

### Style tile
- 8px radius, raised (lit when selected or hovered), 1px border (accent when selected, hairline otherwise), 8px padding (10px bottom). A 60px taskbar-coloured art well, 5px radius, holding the section rendered in that style; label 12px/600, note 11px muted.

### Limit profile (signature)
The ceiling line over a hypsometric profile.
- **Ground lines:** a hairline at 0%; a warn-tinted line at 75%; on big graphs, hairlines at 25% and 50% too.
- **Terrain:** the usage path drawn three times, clipped to bands: below 75% accent (gradient fill 34% to 6%, 1.5px stroke), 75 to 95% warn (30% fill), above 95% crit (35% fill).
- **Ceiling:** a dashed 1px line (3px dash, 3px gap) in ink at 55%, across the top.
- **Now pin:** an 8px raised dot with a 1.5px ink ring at the latest reading, on a 1px ink-30% stem to the floor.
- **Reset flag:** a faint pennant and 1px post at the window's far end.
- **In a row:** name and window (13px soft, 11px faint) at left, the figure and reset line right-aligned at right. On a page: name, reset and time left, figure and headroom on one line, then a 120px profile and an 11px faint axis.

### Meter
- One cell of the This PC strip: 15px muted icon, 12px soft name, 11px faint note; a 22px figure with a 12px unit; a 4px hairline track with a level-coloured fill (accent, warn, crit), 2px radius; an 11px muted detail line. 18px side padding, 14px top and bottom.

### Taskbar replica
- The widget rendered at its real colours on a taskbar-coloured 10px block (12px vertical padding). On the Taskbar page it sits in a rail-coloured deck; each section is a pressable spot, and a 2px bar slides (160ms ease-out) over the section being edited.

### Mark
- "Levels" (`assets/logo.svg`, 16-unit grid; drawn in the rail at 24px, 1.5x): a #121513 tile with a #2C3530 edge, a #F2F3EF ceiling bar, and three levels in amber, mint and #3E8A70 moss below it. The same tile in both themes.

## Do's and Don'ts

### Do:
- **Do** take every figure's colour from `Levels.color(level)`: ink, warn at 75%+, crit at 95%+, faint with no data.
- **Do** draw a limit as a profile under the dashed ceiling with its pin and reset flag, whenever the window has history.
- **Do** define every colour as a light/dark pair in `Theme`; the window follows Windows.
- **Do** separate surfaces with a tonal step or a 1px hairline.
- **Do** give anything clickable `Pressable`, so it gets Tab, Space/Enter and the accent focus ring.
- **Do** keep "Unofficial. Not affiliated with Anthropic or OpenAI." at the rail's foot.

### Don't:
- **Don't** build metric cards of equal size with progress bars; the profile is the unit.
- **Don't** use amber or red for anything but a crossed threshold.
- **Don't** add shadows.
- **Don't** colour Headroom chrome with clay or other provider colours.
- **Don't** set body or caption text in a colour lighter than muted; faint is for marks, flags and off states, not words someone needs to read.
