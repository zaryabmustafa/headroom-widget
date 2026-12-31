# Headroom — dev plan

Windows 11 taskbar widget: Claude Code + Codex usage limits, plus RAM.
Fork of `AbdoSarmini/claude-usage-widget-for-windows-taskbar` v1.2.0 (MIT, Rust, Win32 only).
Public at <https://github.com/zaryabmustafa/headroom-widget>.

Current look (no dividers inside a section, one after each section):

```
✳ 5h 24%  W 82% |  ֎ 5h 12%  W 40% |  ▭ 61% |      (֎ = OpenAI mark, ▭ = RAM-stick icon)
```

---

## 1. Status (2026-11-13)

**Released: v0.1.11** (Latest, built by GitHub Actions). Phases A–C done; D closed (stay read-only); Phase E mostly done (signing, updater left).

| Item | State |
|---|---|
| Upstream imported | `8ce153f` |
| Codex provider, RAM, section layout, rename | `9647666` |
| Phase A: Windows build | Done. Rust 1.100 + VS 2022 Build Tools. Compiled first try with no code changes |
| Phase B: taskbar checks | Done, all items |
| Fixes, features, brand, cleanup | `5fc26b9` (see §2) |
| v0.1.0 release | Built locally, published |
| Icon edge + v0.1.1 | `dea8257`, `3954603`; built locally, published |
| GitHub Actions release build | `82a5dd5`…`e693aa5`; dry run passes in ~1m15s, no warnings. Tag-triggered publish not yet exercised |
| Release docs | `d63b43e`: `docs/RELEASING.md` |
| Phase C: polish | Done, shipped in v0.1.2: clippy clean, shorter tooltip + CPU %, click opens that section's page |
| Tests / lint | `cargo test` 7/7; clippy clean (0 warnings) |

---

## 2. Done on 2026-11-13

**Fixes**
- Explorer restart left **two widgets**, one stuck over the pinned icons. Cause: `T_LAYOUT` built a widget on the new taskbar before `TaskbarCreated` arrived, and that handler nulled `s.widget` without destroying it. Now it nulls `s.taskbar`, so `ensure_widget` destroys whatever is alive and recreates exactly one.

**Widget**
- Codex section shows the **OpenAI mark**, drawn at 80% of the icon box so it matches Claude's asterisk visually.
- RAM section shows a **RAM-stick icon** (Lucide `memory-stick`, ISC) in place of the "RAM" label. "Hide icon" brings the text back.
- Both icons come from one `render::draw_mask(mask, size, scale)`: 96×96 alpha masks in `assets/*.a8`, box-filtered to icon size.
- **No dividers inside a section** (`5h` and `W` are spaced, not divided); one divider ends each section.
- **Fable (`F`) hidden by default** (`HideFable` absent → hidden).
- **Menu regrouped:** Show ▸ (5-hour, Weekly, Fable · Codex, RAM) · Appearance ▸ · Accounts ▸ (incl. accounts per column) · Update every ▸ · Start with Windows · actions · Exit. Same IDs and handlers; tick = shown.

**Cleanup** (ponytail audit; source −592 / +95 lines)
- Deleted the dead upstream self-updater (`update.rs`, timer, messages, menu stubs, post-update mutex wait).
- Deleted the claude-swap (`cswap`) integration.
- Dropped `windows-sys` features `Win32_Security_Cryptography`, `Win32_System_Power`. (`Win32_UI_Shell_Common` is needed by the folder picker.)
- `codex.rs` uses `crate::now` instead of its own copy.

**Brand** (`docs/BRAND.md`)
- Mark "Levels": three levels under a ceiling bar; the gap is the headroom. 16-unit grid, `assets/logo.svg`.
- Palette "Ember": charcoal `#1C1917`, ceiling `#FAFAF9`, amber `#F59E0B`, edge `#57534E` (0.5-unit outline added in v0.1.1 so the tile reads on dark backgrounds).
- Tagline: *Know your limits before you hit them.*
- New `assets/icon.ico` (16–256, PNG entries) / `icon.png`; replaces upstream's orange icon.
- README rebuilt: centered logo, tagline, badges (Windows 11, Rust, no admin, MIT, downloads), taskbar screenshot (`assets/screenshot.png`, widget window only; no tooltip, no emails), sections for what it shows, install, menu, privacy, credits.

**Release**
- v0.1.0 and v0.1.1 published with `headroom.exe` + SHA-256 in the notes; downloaded copies verified against local hashes.
- `.github/workflows/release.yml`: `v*` tag → test, build, checksum, artifact, publish (creates the release or re-attaches the exe to an existing one). Manual run = dry run. `actions/checkout@v5`, `actions/upload-artifact@v6` (Node 24).
- `docs/RELEASING.md`: how to cut, dry-run, re-notes, and fix a release.

**Researched and parked:** CPU temperature (see §3).

---

**Load and leak check** (v0.1.3)
- Idle: ~0.03% of one core (0.05 s CPU per 3 min); 18 MB working set, 4 MB private. CPU only moves on fetches.
- No leaks: GDI, USER, handles and memory flat across repeated fetches and 100+ forced redraws (hover stress). Handles rise ~40 during a fetch (WinHTTP + thread) and return. GDI settles at 14 / USER 18 once the tooltip has been shown (its one-time objects).
- Fonts are cached across redraws (`render::font`, keyed by size + face): redraw ≈ 0.75 ms, down from ≈ 1.8 ms.
- Repeated restarts in quick succession can trigger HTTP 429 from the Claude usage endpoint ("Rate limited, retrying later"); it backs off (up to 10 min) and recovers by itself.
**Staying a quiet client** (after a 429 caused by many test restarts)
Every request path, Claude and Codex:
- Poll: default 2 min; **minimum 1 min** (the 30 s option is gone; a saved 30 falls back to 2 min).
- Startup: no request if the last one (any instance) was under 60 s ago. `HKCU\Software\Headroom\LastFetch` (unix s); the first fetch is scheduled for when the minute is up.
- 429: interval doubles per consecutive 429, capped at 10 min. Codex no longer hides a 429 behind the log fallback (it used to report success and keep the normal pace). A Codex 403 (usually Cloudflare) backs off the same way.
- Refused logins are never resent (`api::mark_dead` / `is_dead`): a Claude refresh token rejected by the token endpoint, or an access token that got a 401 (Claude or Codex), isn't used again. Nothing more is sent until Claude Code / Codex writes a new token. Before, a dead Claude login meant a usage GET + token refresh POST every poll, forever. Claude 403 (not a token problem) stays a single GET per poll.
- Codex with an expired token: no request at all (logs only), as before.
- Test: `codex::tests::dead_token_not_resent`.
## 3. Decisions (settled — don't relitigate)

| Decision | Why |
|---|---|
| Fork upstream, don't rewrite | Taskbar embedding, rendering, Claude OAuth refresh already solved |
| Name: **Headroom**; no "Claude"/"Codex" in product name | Trademarks; provider names only in descriptions |
| GPU temperature: `D3DKMTQueryAdapterInfo(KMTQAITYPE_ADAPTERPERFDATA)` (2027-01-01) | Windows' own graphics kernel, WDDM 2.4+, vendor-neutral, no admin, nothing to load. Measured here: within 1 °C of NVML, ~0.2 ms per sample, no handle growth. NVML/NVAPI are NVIDIA only and known to keep laptop GPUs awake. Intel's iGPU reports 0 (no sensor), also through IGCL and Level Zero. A hybrid laptop's discrete GPU isn't queried while PnP says it's powered down; whether sampling delays it going to sleep is **untested** (the dev machine drives a monitor from it) |
| CPU temperature: Intel's `EsifDeviceInformation` WMI block, unlocked once (owner's call, 2027-01-01) | Nothing else is readable as a standard user here: Thermal Zone and MPTF counters have no instances, `MSAcpi_ThermalZoneTemperature` not supported, Lenovo's `GetCPUTemp` needs admin and returns 0. `temps::share_cpu` runs elevated once: `EventAccessControl` adds `WMIGUID_QUERY` for BUILTIN\Users on GUID `ab27db29-db25-42e6-a3e7-28bd46bdb999` (checked: every other access entry unchanged; undo is `EventAccessRemove`). No driver, no service. Read with `WmiOpenBlock` + `WmiQueryAllDataW`, ~0.5 ms. Sensors are unnamed; the CPU is the adjacent pair with equal temperature and both drawing power (67 → 97 °C under load here, also fits a published ThinkBook log). Values are whole °C, not the documented 1/10 K. **Not checked yet**: that it survives a reboot (another project lost the class after one), and the Allow button on a PC still locked. AMD and PCs without Intel DTT: hidden. PawnIO would cover them but is a kernel driver + admin service: no |
| Codex: **read-only**, no token refresh (v1) | Access token ~1h; refreshing could rotate the refresh token and sign Codex CLI out |
| Codex fallback: last `rate_limits` event in session logs, shown dimmed | Numbers only move while Codex is in use anyway |
| Label windows by **length**, not position | OpenAI has switched the 5h window off before |
| Self-update **removed** | Upstream updater would replace Headroom with the original exe; it was dead code |
| Codex mark = OpenAI logo (owner's call; was `>_`) | Recognizable at a glance. `assets/codex_mark.a8` from Simple Icons `openai.svg` (simple-icons@11.0.0) via WPF `Geometry.Parse`. Shipped publicly; **owner decided to keep it** (2026-11-13) |
| RAM mark = Lucide `memory-stick` (ISC) | `assets/ram_mark.a8`, same pipeline (stroke 2, round caps) |
| CPU section: busy % from `GetSystemTimes`, mark = Lucide `cpu` | Same 2 s timer as RAM; `assets/cpu_mark.a8` |
| Drives section: % used of fixed drives, mark = Lucide `hard-drive` | Sampled every 60 s; USB/network/optical left out; at most 3 shown (one per group slot), all in the tooltip; per-drive ticks under Show → Drives |
| Ported upstream v1.3.0 (2026-11-16): 75/95 warning colors, ring number fit, ClearType, vertical taskbar | Skipped its niche ring options, Hide %, dev fake data |
| Per-section look (remaining, labels, icon, rings) + Slint settings window | `headroom.exe --settings`, a separate process: widget's Win32 loop untouched, nothing in memory when closed. Registry is the contract; the window posts `WM_APP_RELOAD` to `HeadroomCtl`. Old global keys are the fallback for per-section ones. Slint (software renderer, winit) over egui (doesn't look like Windows) and WebView2 (50–100 MB while open). Royalty-free licence: badge in README |
| Fable limit hidden by default | Rarely relevant; one menu tick away |
| Brand palette "Ember" | Owner's pick over graphite+mint, traffic, aurora, ink, lime |
| Releases built by GitHub Actions from tags | Reproducible, not tied to one PC |
| Single exe, no admin, no service | Keep upstream's deployment model |

---

## 4. Architecture

```
main.rs    Win32 windows, timers, menu, tooltip, settings, accounts
  ├─ Provider { Claude, Codex }  → dispatches fetch() / label()
  ├─ Account { id, dir, kind, usage, … }   (one per login folder)
  ├─ sample_ram()  every 2 s (T_RAM)
  └─ ensure_widget() → builds one render::Model per section
                       → render::render() each → render::compose() → UpdateLayeredWindow
api.rs     Claude: .credentials.json, OAuth refresh (Claude Code's lock protocol), /api/oauth/usage
codex.rs   Codex: auth.json, JWT exp/email decode, wham/usage, session-log fallback
render.rs  Model { mark: Mark, labels, … }; render(); compose(); draw_mark() (Claude);
           draw_mask() for Codex / RAM from assets/*.a8
http.rs    WinHTTP client (UA "headroom/0.1")

assets/    icon.ico, icon.png, logo.svg (brand); codex_mark.a8, ram_mark.a8 (section marks);
           screenshot.png (README)
.github/workflows/release.yml   tag → build + publish
docs/      DEVPLAN.md (this), BRAND.md, RELEASING.md
```

Shared data type: `api::Usage { five_hour, has_five_hour, weekly, fable, from_log }`.

### Endpoints

| Provider | Credentials | Request | Parsed |
|---|---|---|---|
| Claude | `%USERPROFILE%\.claude\.credentials.json` (`CLAUDE_CONFIG_DIR`) → `claudeAiOauth.accessToken` | `GET https://api.anthropic.com/api/oauth/usage` + `anthropic-beta: oauth-2025-04-20` | `five_hour`, `seven_day` `.utilization` / `.resets_at` |
| Codex | `%USERPROFILE%\.codex\auth.json` (`CODEX_HOME`) → `tokens.access_token`, `tokens.account_id` | `GET https://chatgpt.com/backend-api/wham/usage` + `ChatGPT-Account-Id`, `originator: codex_cli_rs`, codex-style UA | `rate_limit.{primary,secondary}_window` `.used_percent` / `.limit_window_seconds` / `.reset_at` |
| Codex fallback | `.codex\sessions\YYYY\MM\DD\*.jsonl` (newest 7 days) | none | last line containing `rate_limits`: `{primary,secondary}.used_percent`, `window_minutes`, `resets_at` or `resets_in_seconds` |

Both usage endpoints are undocumented. Each provider fails independently (`–` for that section only).

### Settings (`HKCU\Software\Headroom`)

Upstream DWORDs (IntervalSeconds, FontSize, IconSize, HideIcon, PixelIcon, Rings, RingText, RollNumbers, HideFiveHour, HideWeekly, HideFable, HideLabels, OnLeft, ShowRemaining, AccountsPerColumn) plus:

| Name | Type | Meaning |
|---|---|---|
| `Accounts` | REG_SZ, `\|`-separated | Claude config dirs (empty → default dir) |
| `CodexAccounts` | REG_SZ, `\|`-separated | Codex dirs. **Absent** → auto-add default if `auth.json` exists. **Present but empty** → none |
| `HideCodex` | DWORD | Hide Codex section |
| `HideRam` | DWORD | Hide RAM section |
| `HideFable` | DWORD | **Absent → hidden** (Headroom default; upstream showed it). `0` shows it |
| `LastFetch` | DWORD | Unix seconds of the last request; spaces requests across restarts |

Autostart: `HKCU\…\Run\Headroom`. Single instance: mutex `Local\Headroom.Singleton`.

---

## 5. Phases

Dev machine: Lenovo Legion Pro 5i (i9-14900HX, 32 GB), Windows 11 LTSC 26100. Claude Code and Codex both on **Windows** (not WSL).
Toolchain isn't on PATH in shells opened before the install: use `$env:USERPROFILE\.cargo\bin`.

### Phase A — get it compiling  ✓ done
Built clean on first try; no code changes were needed.

### Phase B — verify on the taskbar  ✓ done
| Check | Result |
|---|---|
| Claude section | ✓ matches `/usage` |
| Codex section | ✓ `W 100%`, no `5h` (weekly-only `prolite` plan); live from `wham/usage`, no 403; matches session log |
| Codex stale path | ✓ test instance with `CODEX_HOME` → copy holding an expired fake token + one real session log: section dims, tooltip "From Codex's logs" |
| RAM | ✓ 85% vs 84.4% from the OS |
| Light + dark taskbar | ✓ |
| Width at 125% / 150% | ✓ no overlap |
| Hover pill | ✓ one continuous pill across all three sections |
| Explorer restart (`taskkill /f /im explorer.exe; start explorer`) | ✓ after the duplicate-widget fix |
| Sleep / resume | ✓ refetches on wake |
| Menu toggles | ✓ Show → Codex / RAM resize immediately |

**If `wham/usage` returns 403 from Cloudflare:** the UA/header set is the suspect. Compare with Codex CLI's own request headers (`codex-rs`), not guesses.

### Phase C — polish  ✓ done (v0.1.2)
- ✓ Trademark: **keep** the OpenAI mark (owner's decision).
- ✓ The two open Phase B checks (stale path, hover pill).
- ✓ Clippy clean: auto-fixes, `RowKey` type alias, `sort_by_key(Reverse)`, dropped a needless `mut`.
- ✓ Tooltip rewritten: blocks per provider (Claude first), only the limits the widget shows, `N% used` (or `left`), reset as clock time + countdown when under a day, `RAM x / y GB · CPU n%`, one `Updated` line (oldest fetch).
- ✓ Left-click opens the clicked section's page: Claude → claude.ai usage, Codex → ChatGPT Codex usage, RAM → Task Manager. `ensure_widget` stores each section's right edge (`State::sections`) after `compose`.
- ✓ CPU load % in the tooltip (`GetSystemTimes` delta on the 2 s RAM timer). The tooltip text refreshes on that timer only while hidden.
- Skipped: compact mode. *Appearance → Hide labels* already gives `37% 19% | 100% | 77%`; add when width is still a problem.
- Not yet tried with a real mouse: clicking each section.
- Seen while testing (also in v0.1.1, so not new): after the cursor jumps between points (synthetic moves from the test tool), the tooltip can show as a one-line, cut-off box (`HeadroomClaude Code · z…`) instead of the multi-line one. Not seen with a real mouse so far. If users hit it, look at `TTF_SUBCLASS` relaying and re-sending `TTM_SETMAXTIPWIDTH` on `TTN_SHOW`.
### Phase D — Codex token refresh  ✗ closed: stay read-only (2026-11-13)
Gate rule was "rotation + no lock → keep read-only". Findings from `openai/codex` (`codex-rs/login/src/auth/manager.rs`, `storage.rs`, `storage_commit.rs`):
- Refresh: `POST https://auth.openai.com/oauth/token`, JSON `{grant_type: refresh_token, client_id: app_EMoamEEZ73f0CkXaXp7hrann, refresh_token}`. **Refresh tokens rotate**, and the server detects reuse (`refresh_token_reused` → Codex tells the user to log out and sign in again).
- Codex writes `auth.json` atomically (temp + rename) under two sidecar locks (`auth.lock`, `auth.json.lock`) with compare-and-swap, and adopts tokens another process wrote. **But the network call happens outside the locks**, so two refreshers can POST the same token. Whoever is second gets `refresh_token_reused`, and if that's Codex, its session breaks.
- Codex refreshes 5 min before the access token's `exp` (or after 8 days via `last_refresh` when `exp` is unreadable) and on 401. Credentials may also live in the OS keyring (`cli_auth_credentials_store = keyring|auto`), where `auth.json` isn't authoritative.

Verdict: the race can't be closed from outside Codex, so the log fallback stays. If ever revisited, the only near-safe variant is: refresh only after `exp` has passed, only while no `codex` process runs, only in `File` store mode, mirror Codex's locked compare-and-swap write, and never retry after a reuse/expired/invalid_grant error.
### Phase E — packaging  (mostly done)
- ✓ Own icon and brand (`docs/BRAND.md`).
- ✓ README with screenshot and badges.
- ✓ Release build in GitHub Actions (`docs/RELEASING.md`). First tag-triggered publish: v0.1.2, passed; notes edited by hand afterwards.
- ✓ Installer: `installer/headroom.iss` (Inno Setup 6). Per-user to `%LOCALAPPDATA%\Programs\Headroom`, no admin, Start-menu shortcut, Apps-list entry, optional start-at-sign-in. Closes a running copy before install/uninstall; uninstall also removes the Run value and `HKCU\Software\Headroom`. Built by the release workflow as `headroom-setup.exe` next to the portable exe. Tested locally: silent install + uninstall leave nothing behind.
- ✓ Community files (CONTRIBUTING, SECURITY, CODE_OF_CONDUCT, issue forms, PR template), CI on push/PR, rulesets on `main` and `v*` tags (admin bypass).
- Code signing: unsigned exe → SmartScreen warning on first run.
- Optional: a self-updater for Headroom releases (upstream's `update.rs` is in git history at `9647666`).

---

### Phase F — Clean up  (planned 2026-12-03, not started)

Goal: scan **every internal drive**, show where the space went, and free what can safely go, from the Headroom window. No admin, no service, nothing running in the background, numbers that match what Explorer will show afterwards.

#### F.0 What the dev machine looks like (measured 2026-12-03, standard user)

| Drive | Size | Free | Where the space is |
|---|---|---|---|
| C: | 953 GB | 141 GB | Users 554 (AppData 264: **WSL disk 121**, Ferry 54, OmniVoice 18; **Downloads 207**, mostly `.doi` 114 + `.bin` 90, all < 30 days old; `.codex` 34; `.gradle` 12), Program Files 202, Windows 45 |
| D: | 977 GB | **29 GB (97 %)** | Development 528 (Unity games 383: `Library` 186, `.git` 101 of which ~95 LFS, Assets 42), Unity 167 (old projects, `Library` 75), Backups 130, Cloud 81, Temp + tmp 16 |
| E: | 886 GB | 210 GB | Games: SteamLibrary 356, Overwatch 81, CoD MWII 80, Battlefield 6 50, CoD 42, Wolfenstein 39 |
| Q:–Y: | 9.3 TB | 1.6 TB | Network (7 letters, one NAS). **Not scanned** |

What can go back without loss, all drives:

| What | Size | How it comes back |
|---|---|---|
| Unity `Library\` (68 projects) | 305 GB | Unity re-imports on open (minutes to an hour) |
| Git LFS cache in `.git\lfs` | ~95 GB | `git lfs prune` keeps what the checkout and unpushed commits need |
| Codex session logs `.codex\sessions` | 26 GB | Gone (history only; Headroom's fallback needs 7 days) |
| `node_modules` (59) | 17 GB | `npm install` |
| Cargo `target\`, Flutter `build\` | 18 GB | Rebuild |
| Package caches (gradle 12, npm 4, uv 2.5, pip, cargo, nuget) | 19 GB | Re-download |
| Unity `Builds\` | 10 GB | Rebuild, but may be the only copy of a release |
| `%TEMP%`, shader caches, crash dumps | 3 GB | Regenerated |

Needs the user, not a delete button: Downloads 207, Backups 130, Cloud 81, installed games ~650, WSL disk 121 (space freed inside Linux isn't returned to Windows until the disk is compacted), unknown app data (Ferry 54, OmniVoice 18).

So the feature is two things: **a map** (what's big, on every drive) and **a cleaner** (only for what's provably rebuildable). The map is what makes "scan all drives" useful; the cleaner stays narrow.

#### F.1 Decisions

| Decision | Why |
|---|---|
| Scan all `DRIVE_FIXED` drives, automatically | Same rule as the Drives section. Network drives left out (here: 7 letters, one 9.3 TB NAS, slow and shared). Removable drives left out |
| No RAM cleaner | Standby purge needs `SeProfileSingleProcessPrivilege` (admin). `EmptyWorkingSet` only makes the number drop while apps fault their pages back in, slower. RAM click already opens Task Manager |
| Only delete what a **marker proves** is rebuildable, or a known cache path | A name alone (`build`, `Library`, `target`) is not proof; `D:\Backups` and `Downloads` hold user data |
| Everything else is **show only**: size, age, "Open in Explorer", or the owner's own uninstall | Headroom doesn't know if a 90 GB `.bin` is junk |
| Permanent delete, never the Recycle Bin | Moving 300 GB to the bin frees nothing; the confirm dialog says so |
| Scan only when the user asks (page open → last result; **Scan** button) | "Nothing running that isn't needed". No schedule; Storage Sense exists for that |
| Last scan cached in `%LOCALAPPDATA%\Headroom\scan.tsv` | The page opens instantly; the widget tooltip can quote it without scanning |
| Scan threads at background I/O priority (`THREAD_MODE_BACKGROUND_BEGIN`) | The PC stays usable during a full-disk walk |
| Claude Code transcripts not deleted | Claude Code prunes them itself (`cleanupPeriodDays`); Headroom doesn't edit its settings |

#### F.2 The scan

One walk per drive, drives in parallel (separate disks), a small pool (4 threads) inside a drive. `FindFirstFileExW(FindExInfoBasic, FIND_FIRST_EX_LARGE_FETCH)`; sizes from directory entries, no file opens. Measured reference: `robocopy /L` over ~2.7 TB took a few minutes with 8 jobs; target is the same or better, with a progress line (drive, GB counted) and **Cancel**.

Rules while walking:
- **Never follow reparse points** (junctions, symlinks, OneDrive/WSL mounts): don't descend, don't count.
- Files with `RECALL_ON_DATA_ACCESS` / `OFFLINE` (cloud placeholders) count as 0 on disk.
- Sparse/compressed files (`.vhdx`, NTFS-compressed): `GetCompressedFileSizeW` for the real on-disk size.
- Skipped, sized from outside where possible: `$RECYCLE.BIN` (`SHQueryRecycleBinW`), `System Volume Information`, `pagefile.sys` / `hiberfil.sys` / `swapfile.sys` (shown as "Windows: page and hibernation files", sizes from directory entry).
- Not walked: `C:\Windows`, `Program Files`, `Program Files (x86)`, `ProgramData`: shown as one row each with their size from a single quick walk, labelled "Windows and installed apps". Access-denied folders (other users' profiles) counted as "not readable", never retried as admin.
- Stops descending into a found candidate (`Library`, `node_modules`, `target`, `.git`): sized, not searched.

What the walk produces:
1. **Map**: size per folder down to depth 3 on each drive, plus the 20 biggest folders anywhere and the 20 biggest files (≥ 1 GB).
2. **Candidates** (F.3).
3. **Known places** (F.4).

#### F.3 Rebuildable project folders (any drive)

| Folder | Only if beside it | Note shown |
|---|---|---|
| `Library\` | `Assets\` + `ProjectSettings\` (Unity) | Re-imports on next open; can take a while |
| `Temp\`, `Logs\`, `obj\` | same Unity markers | Regenerated |
| `target\` | `Cargo.toml` | Rebuilds |
| `node_modules\` | `package.json` | `npm install` |
| `build\`, `.dart_tool\` | `pubspec.yaml` | Flutter rebuilds |
| `.gradle\`, `build\` | `settings.gradle(.kts)` / `build.gradle(.kts)` | Rebuilds |
| `.venv\` | `pyproject.toml` or `requirements.txt` | Recreate the venv |
| `.git\lfs\objects` | `.git\` + `git lfs` on PATH | Action runs **`git lfs prune`** in that repo (git's own rules), not our delete |

- **Projects in use are left out entirely** (owner, 2026-12-03: "smart enough to not include actual projects"). A project is in use if **any** of these is within the idle window (default 30 days):
  - Unity Hub opened it: `%APPDATA%\UnityHub\projects-v1.json` → `data.*.path` + `lastModified` (ms). Measured: Hub says game 57 was opened 2026-11-23, while its `Library` folder date said 5 weeks, so folder dates alone are wrong.
  - Last git commit: `.git\logs\HEAD` last line's timestamp (no `git` process needed).
  - Newest edit to the project's own files: top level, `ProjectSettings\`, `Assets\` one level deep, `src\`, lock files. Never the cache folder's own time (Unity touches `Library` on open).
  - Open right now: `Temp\UnityLockfile` locked.
- In-use projects aren't rows. One collapsed line, "Left out: 23 projects in use · 312 GB", lists each with its reason (opened in Unity Hub 2 days ago, committed today, open now).
- Uncommitted changes don't make a project "in use" on their own (Unity churns `.meta` files), but the count is shown in the reason when present.
- Unused projects: one row per project, ticked, with the reason it counts as unused (e.g. "Not in Unity Hub · last commit 7 weeks ago") and the folder that goes ("Library", "build + .dart_tool"). `Builds\` is **never** offered (may be the only copy of a release); it shows in Review yourself only if big.
- Git LFS: only for unused repositories, same rule.
- Files held by `cargo`/`node` fail to delete and are counted as failed. "Never offer this" per row → `CleanSkip`.

#### F.4 Known places (per user)

| Row | Path | Rule | Ticked |
|---|---|---|---|
| Temporary files | `%TEMP%` | older than 24 h, skip locked | yes |
| Recycle Bin | all fixed drives | `SHEmptyRecycleBinW` (we confirm ourselves) | yes |
| Crash dumps, error reports | `CrashDumps`, `Microsoft\Windows\WER` | all | yes |
| Codex session logs | `$CODEX_HOME\sessions\YYYY\MM\DD` | day folders older than N (default 30, floor 8), skip any with a file modified inside N | no |
| Package caches | gradle `caches`, npm-cache, uv, pip, yarn, pnpm store, cargo `registry\cache`, nuget | whole cache, one row each | no |
| Shader caches | `D3DSCache`, `NVIDIA\DXCache`/`GLCache`, AMD `DxCache` | all ("games stutter once") | no |
| Claude Code transcripts | `.claude\projects` | **show only** + "Claude Code removes these after `cleanupPeriodDays`" | — |

#### F.5 Review yourself (show only, no delete)

- **Biggest folders and files** from the map not covered above (here: Downloads, Backups, Cloud, Ferry, OmniVoice): size, last modified, *Open in Explorer*.
- **Steam games**: each `steamapps\appmanifest_*.acf` gives `name`, `SizeOnDisk`, `LastPlayed`; sorted by last played; action *Uninstall* → `steam://uninstall/<appid>`. Other games/apps: one link to `ms-settings:appsfeatures`.
- **WSL disks**: each `ext4.vhdx` (real on-disk size) with its distro name; note: space freed inside Linux isn't given back until compacted. Action: show the command (`wsl --manage <distro> --set-sparse true`), don't run it.
- **System files** (Windows Update cache, Delivery Optimization, old Windows): need admin → button opens `ms-settings:storagesense`.

#### F.6 Page layout (Headroom window, new page "Clean up" after This PC)

1. One bar per drive: used, of which *cleanable* (rebuildable + known places, ticked or not) in the accent, free. "Scanned 2 h ago · Scan again".
2. **Safe to clean** (F.4 rows).
3. **Rebuildable projects** (F.3, by project).
4. **Review yourself** (F.5).
5. Footer: **Clean selected — N GB** → confirm dialog (list, total, "deleted permanently") → result: freed GB (measured: drive free space before/after, not our own sum), N files couldn't be deleted (expand for paths).

Design through the existing Relief Map / Paper system (`DESIGN.md`); run the impeccable flow on the page before building it.

#### F.7 Widget

- Drives tooltip adds one line from `scan.tsv` when a drive is ≥ 90 % full: `D: 97 % · ~180 GB rebuildable (scanned 2 d ago)`. No scan from the widget, ever.
- Right-click menu: **Clean up…** opens the window on that page (`--settings --page cleanup`).

#### F.8 Safety rules (non-negotiable)

- Delete only paths produced by this scan, re-checked at delete time: marker still beside it, still not a reparse point, canonical path still under the same drive root, not in `CleanSkip`.
- Never delete outside a candidate folder or a known-place root; no `remove_dir_all` on a path we didn't walk ourselves; each entry `symlink_metadata` first.
- Never touch: `C:\Windows`, Program Files, ProgramData, other users' profiles, anything not matching F.3/F.4.
- Per-file errors skipped and counted, never retried, never elevated.
- No automatic or scheduled cleaning.

#### F.9 Code

- `src/cleanup.rs` (new): `walk(drive) -> Map`, `classify(&Map) -> Vec<Item>`, `clean(&[Item]) -> Freed`; F.3 and F.4 as const tables; Steam `.acf` parse (few lines, key/value). `headroom.exe --scan` prints the report to stdout (dev check, and a CLI for free).
- `src/settings_ui.rs` + `.slint`: the page; work on `std::thread`, results via `slint::invoke_from_event_loop`.
- `src/main.rs`: menu item, tooltip line.
- Registry: `CleanIdleDays` (30), `CleanCodexDays` (30, ≥ 8), `CleanTicks` (bitmask of F.4 rows), `CleanSkip` (`|`-separated paths or drive roots never offered).
- Cargo features: none new expected (`Win32_Storage_FileSystem`, `Win32_UI_Shell`, `Win32_System_Threading` are in).
- Tests (`cleanup::tests`, temp dirs): marker rules (no `Assets` → `Library` not offered); junction inside a root not followed; idle uses project files not `Library` time; Codex floor 3 → 8; `CleanSkip` honoured; delete re-check refuses a path whose marker vanished; `.acf` parse.

#### F.10 Build order

1. Engine + `--scan` CLI + tests. Check: its totals within ~1 % of the robocopy numbers above; full scan time on this machine recorded here.
2. Page, read-only (map + lists, no delete button).
3. Delete for F.4, then F.3, then `git lfs prune`.
4. Widget tooltip line + menu item.
5. Release notes: what it deletes, what it never touches.

#### F.11 Check before building

- Does Codex prune `sessions\` itself? If yes, show its setting instead of deleting.
- `SHEmptyRecycleBinW` / `SHQueryRecycleBinW` as a standard user: expected to cover only this user's bins.
- `wsl --manage --set-sparse` without admin, and which WSL version added it.
- `git lfs prune` on a big game repo here (e.g. game 57): what it frees, how long it takes.
- What Ferry (`AppData\Local\Ferry`, 54 GB, `snapshots`, `cargo`) is, so the review list can name it rather than guess.

## 6. Constraints for whoever picks this up

- Don't refresh or rewrite Codex's `auth.json`.
- Don't bring back the upstream updater as-is.
- No kernel drivers or services. CPU temperature only by the route in §3.
- Clean up deletes only what a marker proves is rebuildable or a known cache path (Phase F.8); everything else is show-only. No RAM "cleaning".
- Keep upstream's MIT `LICENSE` and the attribution in README.
- No telemetry; only `api.anthropic.com`, `platform.claude.com`, `chatgpt.com` are contacted.
- Keep source files LF (`git ls-files --eol`); PowerShell's `WriteAllLines` writes CRLF.
