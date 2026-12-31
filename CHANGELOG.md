# Changelog

What changed in each Headroom release. Downloads are on the [Releases](https://github.com/zaryabmustafa/headroom-widget/releases) page.

## v0.1.14 — 2027-01-01

### Added
- **CPU and GPU temperature** on the taskbar, in °C, as two sections with their own icons. Turn each on or off, or change its look, on the Taskbar page or in the right-click menu. Numbers change colour as they near the limit, and both are in the tooltip.
  - **GPU:** works with any graphics card whose driver reports a temperature. Nothing to set up.
  - **CPU:** works on Intel laptops with Intel's Dynamic Tuning driver. Windows keeps that sensor for administrators, so click **Allow** on the This PC page first; Windows asks for admin rights. It lets every user of the PC read that one sensor, and `headroom.exe --lock-cpu-temp`, run as administrator, takes it back.
  - A section stays hidden when the PC has no sensor for it. That includes CPU temperature on AMD and most desktop PCs.
- **Temperatures** on the This PC page: each reading next to its limit.

## v0.1.13 — 2026-12-03

### Added
- The widget's tooltip shows how much can be cleaned on each drive, from the last Clean up scan (for example `D: 18.5 GB free of 977 GB · 127 GB can be cleaned`). It appears on drives with 1 GB or more to clean, with when the scan ran. The widget never starts a scan on its own.

### Fixed
- A tall tooltip no longer slips behind the taskbar and hides its last line; it now sits just above the widget.

## v0.1.12 — 2026-12-03

### Added
- **Clean up**, a new page in the Headroom window. It scans every internal drive (read-only, at low priority) and lists what can go:
  - **Safe to clean:** temporary files older than a day, crash dumps, the Recycle Bin, package caches (Gradle, npm, uv, pip, Yarn, pnpm, Cargo, NuGet), shader caches and old Codex session logs. Choose how many days of Codex logs to keep (8, 30 or 90).
  - **Unused projects:** the rebuildable cache folders (Unity `Library`, `node_modules`, `target`, `build`…) of projects you haven't opened in Unity Hub, committed to or edited for 14, 30 or 90 days. Projects in use are left out and listed with the reason, and project caches start unticked.
  - **Git LFS copies** of unused repositories, cleared with `git lfs prune`.
  - **Review yourself:** big folders Headroom can't vouch for, such as games, downloads and WSL disks, with buttons to open them. Nothing in this list is deleted.
- Each drive is drawn as a bar of what's kept, what can be cleaned and what you've ticked. Click a drive to show only its items.
- Cleaning asks you to confirm first, shows progress with a Stop button, and reports the space freed, measured from the drives' free space, plus anything that couldn't be deleted.
- **Clean up drives…** in the widget's right-click menu.

### Changed
- Clicking the widget opens Headroom straight away, on the page for what you clicked: Claude Code, Codex, This PC (RAM and CPU) or Clean up (drives). The usage pages and Task Manager are still in the right-click menu.

### Safety
- Before deleting, each item is checked again: still not a link, its project's marker file still there, the project not opened or edited since the scan, and safe items still inside the places Headroom looks. Dependencies of installed tools (inside AppData or dot folders) are never offered.
