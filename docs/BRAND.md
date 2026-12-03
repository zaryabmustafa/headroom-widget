# Headroom — brand

**Name:** Headroom. **Tagline:** *Know your limits before you hit them.*

**One-liner:** Claude Code and Codex usage limits, plus RAM, in the Windows 11 taskbar.

## Mark

![Headroom mark](../assets/icon.png)

Levels (picked 2026-12-03): three rounded levels (amber, mint, moss) under a
ceiling bar. The wider gap under the ceiling is the headroom. Drawn on a
16-unit grid, every edge on a whole pixel at 16 px.

| File | Use |
|---|---|
| `assets/logo.svg` | Source of truth |
| `assets/icon.ico` | Exe icon: 16/20/24/32/40/48/64/256, PNG entries |
| `assets/icon.png` | 256 px, README / store listings |

Regenerate the `.ico`/`.png` from the SVG's rects if the mark changes
(Pillow: draw each rect at 16x, downsample per size, PNG frames packed into an ICO).

## Colors

Palette "Paper" (picked 2026-12-03; replaces Ember). The app follows Windows light/dark.

| Token | Hex | Use |
|---|---|---|
| Tile | `#121513` | Icon tile, dark ground |
| Edge | `#2C3530` | 0.5-unit inner outline, so the tile reads on dark backgrounds |
| Ceiling | `#F2F3EF` | Ceiling bar; light ground |
| Amber | `#E0A33E` | Top level; warning (75%+) |
| Mint | `#5DB898` | Middle level; accent on dark |
| Moss | `#2F7A63` / `#3E8A70` | Accent on light / bottom level |

In the widget itself, values use the taskbar's own palette.

## Rules

- Provider names appear only in descriptions ("for Claude Code and Codex"),
  never in the product name or the mark.
- The Claude and OpenAI marks appear in the widget to identify sections. They
  aren't part of Headroom's brand, so never use them on the icon, the README
  header or promo art.
- Unofficial: keep the "not affiliated with Anthropic or OpenAI" line wherever
  the product is described.
