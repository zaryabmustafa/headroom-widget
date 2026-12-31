# Headroom

Rust/Win32 taskbar widget (Claude Code + Codex usage, RAM). Fork of claude-usage-widget (MIT).

- Plan, decisions, status, next steps: `docs/DEVPLAN.md` — read it first.
- Build: `cargo build --release` → `target\release\headroom.exe`. Test: `cargo test`.
- Release: bump `Cargo.toml`, push a `v*` tag; Actions builds and publishes. See `docs/RELEASING.md`.
- Every release gets a changelog entry, written for users, not copied from commits:
  - Add a `## vX.Y.Z — YYYY-MM-DD` section at the top of `CHANGELOG.md` (create it if missing) under **Added**, **Changed**, **Fixed** (skip empty ones). One line per change, saying what the user sees and where.
  - Commit it with the version bump, before tagging.
  - Once the workflow has published, put the same section on the release: `gh release edit vX.Y.Z --notes-file <file>`, keeping the SHA-256 lines from the generated notes.
- Windows only (MSVC toolchain). No other runtime deps.
- Don't refresh Codex tokens, don't bring back the upstream self-updater, don't add kernel drivers or services (CPU temp uses Intel's WMI block only, see DEVPLAN §3).
