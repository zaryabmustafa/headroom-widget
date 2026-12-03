//! Clean up: finds what can go on every internal drive, and deletes what the user ticks.
//!
//! One walk per drive (std's `read_dir`, whose entries carry size, attributes and
//! times from the directory listing, so no file is opened). The walk notes project
//! folders whose cache sits beside its marker (`Library` beside `Assets` and
//! `ProjectSettings`, `target` beside `Cargo.toml`...), big folders for the "review
//! yourself" list, and WSL disks. Known caches in the user's profile are sized
//! separately. Projects in use (opened in Unity Hub, committed to, edited within the
//! idle window, or open now) are never offered. Nothing is deleted outside a folder
//! this scan found, and reparse points (junctions, symlinks) are never followed.
//! See docs/DEVPLAN.md, Phase F.

use std::io::{BufRead, Read, Seek, SeekFrom, Write};
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::ptr::null_mut;
use std::sync::Mutex;

const READONLY: u32 = 0x1;
const DIRECTORY: u32 = 0x10;
const REPARSE: u32 = 0x400;
const SPARSE: u32 = 0x200;
const COMPRESSED: u32 = 0x800;
const OFFLINE: u32 = 0x1000;
const RECALL_ON_OPEN: u32 = 0x40000;
const RECALL_ON_DATA: u32 = 0x400000;
const GIB: u64 = 1 << 30;
const DAY: i64 = 86_400;
/// Big folders in the review list: listed from this size, split when bigger than SPLIT.
const REVIEW_MIN: u64 = 5 * GIB;
const REVIEW_SPLIT: u64 = 15 * GIB;
const REVIEW_PER_DRIVE: usize = 6;
/// Folder sizes are kept this deep (drive root = 0), only for folders of 1 GiB or more.
const MAP_DEPTH: u32 = 7;
/// Codex keeps reading the newest 7 days of its logs (codex.rs fallback).
pub const CODEX_MIN_DAYS: i64 = 8;
/// Drive-root folders not walked: Windows and installed apps. Their bytes show as
/// "Windows, apps and folders Headroom can't read" (used minus counted).
const SKIP_AT_ROOT: [&str; 9] = [
    "$recycle.bin", "system volume information", "windows", "program files", "program files (x86)",
    "programdata", "recovery", "$winreagent", "config.msi",
];
/// Folders sized but never searched for projects: they can't hold one worth offering.
const SIZE_ONLY: [&str; 4] = ["node_modules", ".git", "$recycle.bin", ".svn"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Safe,
    Project,
    Lfs,
    Review,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// Delete the targets (after re-checking them).
    Delete,
    RecycleBin,
    /// `git lfs prune` in `path`.
    LfsPrune,
    /// Review rows: open the folder in Explorer.
    Open,
    /// Review rows: Windows' storage settings (system files need admin).
    Storage,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub path: PathBuf,
    pub bytes: u64,
    /// Newest activity in it (unix s); Codex day folders are filtered on this.
    pub ts: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub group: Group,
    pub action: Action,
    /// Drive letter index (A = 0).
    pub drive: u8,
    pub default_on: bool,
    pub name: String,
    pub note: String,
    /// Projects: "Unity", "Rust", "Node", "Flutter", "Gradle", "Python".
    pub kind: String,
    /// Projects: the folders that go ("Library", "build + .dart_tool").
    pub what: String,
    /// Project root, repository, or the folder a review row opens.
    pub path: PathBuf,
    /// Projects: last opened in Unity Hub, last commit, last edit (unix s, 0 = never).
    pub hub: i64,
    pub commit: i64,
    pub edit: i64,
    /// Projects: open in Unity right now.
    pub locked: bool,
    /// Targets are filtered by `ts` against the Codex days setting.
    pub by_age: bool,
    /// Only files older than this many seconds go (temp files).
    pub min_age: i64,
    pub targets: Vec<Target>,
}

impl Item {
    fn new(group: Group, action: Action, drive: u8, name: &str, path: &Path) -> Item {
        Item {
            group, action, drive, default_on: false, name: name.into(), note: String::new(), kind: String::new(),
            what: String::new(), path: path.into(), hub: 0, commit: 0, edit: 0, locked: false, by_age: false,
            min_age: 0, targets: Vec::new(),
        }
    }

    /// The targets that go: all of them, or (Codex logs) those older than `days`.
    pub fn live_targets(&self, now: i64, codex_days: i64) -> impl Iterator<Item = &Target> {
        let cut = now - codex_days.max(CODEX_MIN_DAYS) * DAY;
        self.targets.iter().filter(move |t| !self.by_age || t.ts < cut)
    }

    pub fn bytes(&self, now: i64, codex_days: i64) -> u64 {
        if self.action == Action::RecycleBin || self.group == Group::Review {
            return self.targets.iter().map(|t| t.bytes).sum();
        }
        self.live_targets(now, codex_days).map(|t| t.bytes).sum()
    }

    /// A project counts as in use when open now, or opened, committed to or edited
    /// within `idle_days`.
    pub fn in_use(&self, now: i64, idle_days: i64) -> bool {
        self.locked || [self.hub, self.commit, self.edit].iter().any(|&t| t > 0 && now - t < idle_days * DAY)
    }

    /// Why a project is (or isn't) in use, most telling reason first.
    pub fn reasons(&self, now: i64) -> (String, String) {
        if self.locked {
            return ("Open in Unity right now".into(), String::new());
        }
        let first = if self.kind == "Unity" {
            if self.hub > 0 { format!("Opened in Unity Hub {}", ago(now, self.hub)) } else { "Not in Unity Hub".into() }
        } else {
            self.kind.clone()
        };
        let second = match (self.commit, self.edit) {
            (c, e) if c > 0 && c >= e => format!("last commit {}", ago(now, c)),
            (_, e) if e > 0 => format!("last edit {}", ago(now, e)),
            _ => String::new(),
        };
        (first, second)
    }
}

/// "today", "yesterday", "5 days ago", "7 weeks ago", "Aug 2025".
pub fn ago(now: i64, t: i64) -> String {
    let days = (now - t).max(0) / DAY;
    match days {
        0 => "today".into(),
        1 => "yesterday".into(),
        2..=13 => format!("{days} days ago"),
        14..=90 => format!("{} weeks ago", days / 7),
        _ => {
            let (y, m) = year_month(t);
            const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            format!("{} {y}", M[(m - 1) as usize])
        }
    }
}

/// Civil year and month of a unix time (UTC is close enough for "Aug 2025").
fn year_month(t: i64) -> (i64, i64) {
    let z = t.div_euclid(DAY) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m)
}

#[derive(Clone, Debug, PartialEq)]
pub struct DriveInfo {
    pub letter: u8,
    pub label: String,
    pub total: u64,
    pub free: u64,
    /// Bytes the walk counted (everything it could read outside SKIP_AT_ROOT).
    pub counted: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// When the scan finished (unix s) and how long it took (s).
    pub at: i64,
    pub took: i64,
    pub drives: Vec<DriveInfo>,
    pub items: Vec<Item>,
    /// Claude Code transcripts: shown, never deleted.
    pub claude_bytes: u64,
}

/// Shared between a scan or clean and the window showing its progress.
#[derive(Default)]
pub struct Progress {
    pub stop: AtomicBool,
    /// Scan: bytes counted per drive letter. Clean: bytes deleted in [0].
    pub counted: [AtomicU64; 26],
    pub now: Mutex<String>,
    pub failed: Mutex<Vec<String>>,
}

impl Progress {
    fn at(&self, p: &Path) {
        if let Ok(mut n) = self.now.try_lock() {
            *n = p.display().to_string();
        }
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// FILETIME (100 ns since 1601) to unix seconds.
fn unix(ft: u64) -> i64 {
    (ft / 10_000_000) as i64 - 11_644_473_600
}

/// Bytes a file takes on disk: cloud placeholders take none, sparse and compressed
/// files (WSL disks) their allocated size.
fn file_bytes(path: &Path, md: &std::fs::Metadata) -> u64 {
    let a = md.file_attributes();
    if a & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA) != 0 {
        return 0;
    }
    if a & (SPARSE | COMPRESSED) != 0 {
        use windows_sys::Win32::Storage::FileSystem::GetCompressedFileSizeW;
        let w = crate::http::wide(&path.to_string_lossy());
        let mut high = 0u32;
        let low = unsafe { GetCompressedFileSizeW(w.as_ptr(), &mut high) };
        if low != u32::MAX {
            return ((high as u64) << 32) | low as u64;
        }
    }
    md.len()
}

fn is_reparse(md: &std::fs::Metadata) -> bool {
    md.file_attributes() & REPARSE != 0
}

// ---------- walking ----------

#[derive(Debug)]
struct Project {
    root: PathBuf,
    kind: &'static str,
    /// (folder name, bytes).
    caches: Vec<(String, u64)>,
    lfs: u64,
}

#[derive(Default)]
struct Found {
    /// (folder, depth, bytes not inside a project).
    dirs: Vec<(PathBuf, u32, u64)>,
    projects: Vec<Project>,
    vhdx: Vec<PathBuf>,
}

struct Walk<'a> {
    p: &'a Progress,
    letter: usize,
    found: Mutex<Found>,
}

struct Entry {
    path: PathBuf,
    name: String,
    dir: bool,
    bytes: u64,
}

fn list(dir: &Path) -> Vec<Entry> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    rd.flatten()
        .filter_map(|e| {
            let md = e.metadata().ok()?;
            if is_reparse(&md) {
                return None;
            }
            let path = e.path();
            let bytes = if md.is_dir() { 0 } else { file_bytes(&path, &md) };
            Some(Entry { name: e.file_name().to_string_lossy().into_owned(), dir: md.is_dir(), bytes, path })
        })
        .collect()
}

/// What kind of project `entries` (one folder's listing) is, and its cache folders.
fn project_kind(entries: &[Entry]) -> Option<(&'static str, &'static [&'static str])> {
    let has = |n: &str, dir: bool| entries.iter().any(|e| e.dir == dir && e.name.eq_ignore_ascii_case(n));
    if has("Assets", true) && has("ProjectSettings", true) {
        return Some(("Unity", &["Library", "obj", "Logs"]));
    }
    if has("Cargo.toml", false) {
        return Some(("Rust", &["target"]));
    }
    if has("pubspec.yaml", false) {
        return Some(("Flutter", &["build", ".dart_tool"]));
    }
    if has("package.json", false) {
        return Some(("Node", &["node_modules"]));
    }
    if ["settings.gradle", "settings.gradle.kts", "build.gradle", "build.gradle.kts"].iter().any(|n| has(n, false)) {
        return Some(("Gradle", &["build", ".gradle"]));
    }
    if has("pyproject.toml", false) || has("requirements.txt", false) {
        return Some(("Python", &[".venv"]));
    }
    None
}

/// Inside AppData or a dot folder (.claude, .codex, .next): an installed tool or build
/// output, not a project. Its node_modules or .venv is what makes it run.
fn tool_dir(dir: &Path) -> bool {
    dir.components().any(|c| {
        let n = c.as_os_str().to_string_lossy();
        n.starts_with('.') || n.eq_ignore_ascii_case("AppData")
    })
}

/// The marker a cache folder needs beside it, re-checked just before deleting.
pub fn marker_ok(kind: &str, root: &Path) -> bool {
    let f = |n: &str| root.join(n).is_file();
    match kind {
        "Unity" => root.join("Assets").is_dir() && root.join("ProjectSettings").is_dir(),
        "Rust" => f("Cargo.toml"),
        "Flutter" => f("pubspec.yaml"),
        "Node" => f("package.json"),
        "Gradle" => ["settings.gradle", "settings.gradle.kts", "build.gradle", "build.gradle.kts"].iter().any(|n| f(n)),
        "Python" => f("pyproject.toml") || f("requirements.txt"),
        _ => false,
    }
}

impl Walk<'_> {
    fn count(&self, bytes: u64) {
        self.p.counted[self.letter].fetch_add(bytes, Relaxed);
    }

    /// Sizes a folder without looking for projects in it.
    fn size(&self, dir: &Path) -> u64 {
        if self.p.stop.load(Relaxed) {
            return 0;
        }
        let mut total = 0;
        for e in list(dir) {
            if e.dir {
                total += self.size(&e.path);
            } else {
                total += e.bytes;
                self.count(e.bytes);
            }
        }
        total
    }

    /// Sizes a folder and finds projects in it. Returns (bytes, bytes inside projects).
    fn search(&self, dir: &Path, depth: u32) -> (u64, u64) {
        if self.p.stop.load(Relaxed) {
            return (0, 0);
        }
        if depth <= 3 {
            self.p.at(dir);
        }
        let entries = list(dir);
        let mut total = 0;
        let mut inside = 0;
        if let Some((kind, caches)) = project_kind(&entries).filter(|_| !tool_dir(dir)) {
            let mut project = Project { root: dir.into(), kind, caches: Vec::new(), lfs: 0 };
            for e in &entries {
                if !e.dir {
                    total += e.bytes;
                    self.count(e.bytes);
                } else if caches.iter().any(|c| c.eq_ignore_ascii_case(&e.name)) {
                    let b = self.size(&e.path);
                    total += b;
                    if b > 0 {
                        project.caches.push((e.name.clone(), b));
                    }
                } else if e.name.eq_ignore_ascii_case(".git") {
                    let lfs = e.path.join("lfs").join("objects");
                    project.lfs = if lfs.is_dir() { self.size(&lfs) } else { 0 };
                    total += project.lfs + self.size_except(&e.path, &lfs);
                } else if kind == "Unity" || SIZE_ONLY.iter().any(|s| s.eq_ignore_ascii_case(&e.name)) {
                    total += self.size(&e.path);
                } else {
                    // Monorepos: a project can hold others (packages/*/node_modules).
                    total += self.search(&e.path, depth + 1).0;
                }
            }
            self.found.lock().unwrap().projects.push(project);
            return (total, total);
        }
        for e in &entries {
            if !e.dir {
                total += e.bytes;
                self.count(e.bytes);
                if e.name.eq_ignore_ascii_case("ext4.vhdx") {
                    self.found.lock().unwrap().vhdx.push(e.path.clone());
                }
                continue;
            }
            let lower = e.name.to_ascii_lowercase();
            if depth == 0 && SKIP_AT_ROOT.contains(&lower.as_str()) {
                continue;
            }
            if SIZE_ONLY.contains(&lower.as_str()) {
                total += self.size(&e.path);
                continue;
            }
            let (b, inner) = self.search(&e.path, depth + 1);
            total += b;
            inside += inner;
        }
        if depth > 0 && depth <= MAP_DEPTH && total >= GIB {
            self.found.lock().unwrap().dirs.push((dir.into(), depth, total - inside));
        }
        (total, inside)
    }

    fn size_except(&self, dir: &Path, skip: &Path) -> u64 {
        let mut total = 0;
        for e in list(dir) {
            if e.path == skip {
                continue;
            }
            if e.dir {
                total += self.size_except(&e.path, skip);
            } else {
                total += e.bytes;
                self.count(e.bytes);
            }
        }
        total
    }
}

/// Walks one drive: its root folders spread over a few threads.
fn walk_drive(letter: u8, p: &Progress) -> (Found, u64) {
    let root = PathBuf::from(format!("{}:\\", (b'A' + letter) as char));
    let w = Walk { p, letter: letter as usize, found: Mutex::new(Found::default()) };
    let entries = list(&root);
    let mut total: u64 = entries.iter().filter(|e| !e.dir).map(|e| e.bytes).sum();
    w.count(total);
    let dirs: Vec<&Entry> = entries
        .iter()
        .filter(|e| e.dir && !SKIP_AT_ROOT.contains(&e.name.to_ascii_lowercase().as_str()))
        .collect();
    // A project right at a drive's root is rare; treat the root as a plain folder.
    let next = AtomicUsize::new(0);
    let sum = AtomicU64::new(0);
    std::thread::scope(|sc| {
        for _ in 0..4 {
            sc.spawn(|| {
                background();
                while let Some(e) = dirs.get(next.fetch_add(1, Relaxed)) {
                    let lower = e.name.to_ascii_lowercase();
                    let b = if SIZE_ONLY.contains(&lower.as_str()) { w.size(&e.path) } else { w.search(&e.path, 1).0 };
                    sum.fetch_add(b, Relaxed);
                }
            });
        }
    });
    total += sum.into_inner();
    (w.found.into_inner().unwrap(), total)
}

/// Low I/O and CPU priority for this thread, so the PC stays usable during a scan.
fn background() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
}

/// Internal drives: letter index, label, total, free.
pub fn fixed_drives() -> Vec<(u8, String, u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
    let mask = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();
    for n in 0..26u8 {
        if mask & (1 << n) == 0 {
            continue;
        }
        let root = crate::http::wide(&format!("{}:\\", (b'A' + n) as char));
        // DRIVE_FIXED (3): internal disks. Network, USB sticks and optical drives are left out.
        if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 {
            continue;
        }
        let (mut free, mut total) = (0u64, 0u64);
        if unsafe { GetDiskFreeSpaceExW(root.as_ptr(), null_mut(), &mut total, &mut free) } == 0 || total == 0 {
            continue;
        }
        let mut name = [0u16; 64];
        let ok = unsafe {
            GetVolumeInformationW(root.as_ptr(), name.as_mut_ptr(), name.len() as u32, null_mut(), null_mut(), null_mut(), null_mut(), 0)
        };
        let len = name.iter().position(|&c| c == 0).unwrap_or(0);
        let label = if ok != 0 && len > 0 { String::from_utf16_lossy(&name[..len]) } else { "Local disk".into() };
        out.push((n, label, total, free));
    }
    out
}

fn free_bytes(letter: u8) -> u64 {
    fixed_drives().into_iter().find(|d| d.0 == letter).map_or(0, |d| d.3)
}

// ---------- the scan ----------

/// Scans every internal drive. Stops early (with what it has) when `p.stop` is set.
pub fn scan(p: &Progress) -> Report {
    let started = now();
    let drives = fixed_drives();
    let results: Vec<(u8, Found, u64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = drives
            .iter()
            .map(|d| {
                let letter = d.0;
                sc.spawn(move || {
                    background();
                    let (f, n) = walk_drive(letter, p);
                    (letter, f, n)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let hub = unity_hub();
    let mut items = known_places(p);
    let mut vhdx = Vec::new();
    let mut maps = Vec::new();
    for (letter, found, _) in &results {
        for pr in &found.projects {
            items.extend(project_items(pr, *letter, &hub));
        }
        vhdx.extend(found.vhdx.iter().cloned());
        maps.push((*letter, &found.dirs));
    }
    let drive_infos: Vec<DriveInfo> = drives
        .iter()
        .map(|d| DriveInfo {
            letter: d.0,
            label: d.1.clone(),
            total: d.2,
            free: d.3,
            counted: results.iter().find(|r| r.0 == d.0).map_or(0, |r| r.2),
        })
        .collect();
    for (letter, dirs) in maps {
        items.extend(review_items(letter, dirs, &items, &vhdx));
    }
    for d in &drive_infos {
        let unread = (d.total - d.free).saturating_sub(d.counted);
        if unread >= REVIEW_MIN {
            let system = d.letter == b'C' - b'A';
            let name = if system { "Windows, apps and folders Headroom can't read" } else { "Folders Headroom can't read" };
            let mut it = Item::new(Group::Review, if system { Action::Storage } else { Action::Open }, d.letter, name, Path::new(&format!("{}:\\", (b'A' + d.letter) as char)));
            it.note = if system {
                "Windows Update files and old Windows versions need admin: use Windows' Storage settings.".into()
            } else {
                "System folders and folders this account can't open.".into()
            };
            it.targets.push(Target { path: it.path.clone(), bytes: unread, ts: 0 });
            items.push(it);
        }
    }
    let claude_bytes = dir_bytes(&crate::api::default_dir().join("projects"));
    Report { at: now(), took: now() - started, drives: drive_infos, items, claude_bytes }
}

fn dir_bytes(dir: &Path) -> u64 {
    let p = Progress::default();
    Walk { p: &p, letter: 0, found: Mutex::new(Found::default()) }.size(dir)
}

/// Caches and leftovers in the user's profile.
fn known_places(p: &Progress) -> Vec<Item> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let (Some(local), Some(home)) = (env("LOCALAPPDATA"), env("USERPROFILE")) else { return Vec::new() };
    let letter = |path: &Path| path.to_string_lossy().bytes().next().map_or(2, |c| c.to_ascii_uppercase().wrapping_sub(b'A').min(25));
    // Counted under B:, which is never a fixed drive, so the drives' progress stays true.
    let w = Walk { p, letter: 1, found: Mutex::new(Found::default()) };
    let mut out = Vec::new();
    let t = now();

    // Temporary files older than a day: each top entry with the bytes that would go.
    if let Some(temp) = env("TEMP") {
        let mut it = Item::new(Group::Safe, Action::Delete, letter(&temp), "Temporary files", &temp);
        it.note = "Older than a day, in %TEMP%. Files in use are skipped.".into();
        it.default_on = true;
        it.min_age = DAY;
        for e in list(&temp) {
            let b = old_bytes(&e.path, t - DAY);
            if b > 0 {
                it.targets.push(Target { path: e.path, bytes: b, ts: 0 });
            }
        }
        out.push(it);
    }
    // Recycle Bin, all drives.
    {
        use windows_sys::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
        let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, i64Size: 0, i64NumItems: 0 };
        if unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) } == 0 && info.i64Size > 0 {
            let mut it = Item::new(Group::Safe, Action::RecycleBin, 2, "Recycle Bin", Path::new(""));
            it.note = format!("{} items, all drives", info.i64NumItems);
            it.default_on = true;
            it.targets.push(Target { path: PathBuf::new(), bytes: info.i64Size as u64, ts: 0 });
            out.push(it);
        }
    }
    let mut folders = |name: &str, note: &str, on: bool, dirs: Vec<(&str, PathBuf)>| {
        let mut it = Item::new(Group::Safe, Action::Delete, 2, name, Path::new(""));
        it.default_on = on;
        let mut parts = Vec::new();
        for (label, d) in dirs {
            if !d.is_dir() {
                continue;
            }
            let b = w.size(&d);
            if b > 0 {
                it.drive = letter(&d);
                parts.push((label.to_string(), b));
                it.targets.push(Target { path: d, bytes: b, ts: 0 });
            }
        }
        if it.targets.is_empty() {
            return;
        }
        parts.sort_by_key(|x| std::cmp::Reverse(x.1));
        it.note = if note.is_empty() {
            parts.iter().map(|(l, b)| format!("{l} {}", crate::size_text(*b))).collect::<Vec<_>>().join(" · ")
        } else {
            note.into()
        };
        out.push(it);
    };
    folders("Crash dumps and error reports", "Crash dumps and Windows Error Reporting files", true, vec![
        ("", local.join("CrashDumps")),
        ("", local.join("Microsoft").join("Windows").join("WER")),
    ]);
    folders("Package caches", "", false, vec![
        ("Gradle", home.join(".gradle").join("caches")),
        ("npm", local.join("npm-cache")),
        ("uv", local.join("uv").join("cache")),
        ("pip", local.join("pip").join("Cache")),
        ("Yarn", local.join("Yarn").join("Cache")),
        ("pnpm", local.join("pnpm").join("store")),
        ("Cargo", home.join(".cargo").join("registry").join("cache")),
        ("NuGet", home.join(".nuget").join("packages")),
    ]);
    folders("Shader caches", "NVIDIA, AMD and DirectX. Games stutter once while they rebuild.", false, vec![
        ("", local.join("D3DSCache")),
        ("", local.join("NVIDIA").join("DXCache")),
        ("", local.join("NVIDIA").join("GLCache")),
        ("", local.join("AMD").join("DxCache")),
        ("", local.join("AMD").join("DxcCache")),
    ]);
    // Codex session logs: sessions\YYYY\MM\DD, one target per day.
    let sessions = crate::codex::default_dir().join("sessions");
    let mut it = Item::new(Group::Safe, Action::Delete, letter(&sessions), "Codex session logs", &sessions);
    it.note = format!("Gone for good. The newest {CODEX_MIN_DAYS} days are always kept.");
    it.by_age = true;
    for y in list(&sessions).into_iter().filter(|e| e.dir) {
        for m in list(&y.path).into_iter().filter(|e| e.dir) {
            for d in list(&m.path).into_iter().filter(|e| e.dir) {
                let files = list(&d.path);
                let bytes = files.iter().map(|f| f.bytes).sum();
                let newest = files.iter().filter_map(|f| f.path.metadata().ok()).map(|m| unix(m.last_write_time())).max().unwrap_or(0);
                if bytes > 0 {
                    it.targets.push(Target { path: d.path, bytes, ts: newest });
                }
            }
        }
    }
    if !it.targets.is_empty() {
        out.push(it);
    }
    out
}

/// Bytes of files under `path` last written before `cut`.
fn old_bytes(path: &Path, cut: i64) -> u64 {
    let Ok(md) = std::fs::symlink_metadata(path) else { return 0 };
    if is_reparse(&md) {
        return 0;
    }
    if !md.is_dir() {
        return if unix(md.last_write_time()) < cut { file_bytes(path, &md) } else { 0 };
    }
    std::fs::read_dir(path).map_or(0, |rd| rd.flatten().map(|e| old_bytes(&e.path(), cut)).sum())
}

/// Unity Hub's project list: lowercase path → last opened (unix s).
fn unity_hub() -> Vec<(String, i64)> {
    let Some(appdata) = std::env::var_os("APPDATA") else { return Vec::new() };
    let text = std::fs::read_to_string(PathBuf::from(appdata).join("UnityHub").join("projects-v1.json")).unwrap_or_default();
    parse_hub(&text)
}

/// `{"data": {<key>: {"path": ..., "lastModified": ms}}}`.
fn parse_hub(text: &str) -> Vec<(String, i64)> {
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let Some(data) = v["data"].as_object() else { return Vec::new() };
    data.values()
        .filter_map(|p| Some((p["path"].as_str()?.to_lowercase(), p["lastModified"].as_f64().unwrap_or(0.0) as i64 / 1000)))
        .collect()
}

/// The last time HEAD moved (commit, checkout), from `.git\logs\HEAD`'s last line.
fn last_commit(root: &Path) -> i64 {
    let Ok(mut f) = std::fs::File::open(root.join(".git").join("logs").join("HEAD")) else { return 0 };
    let len = f.metadata().map_or(0, |m| m.len());
    let _ = f.seek(SeekFrom::Start(len.saturating_sub(4096)));
    let mut tail = String::new();
    let _ = f.read_to_string(&mut tail);
    tail.lines().rev().find_map(parse_reflog).unwrap_or(0)
}

/// `<old> <new> Name <mail> <unix> <tz>\t<message>` → unix.
fn parse_reflog(line: &str) -> Option<i64> {
    let head = line.split('\t').next()?;
    let mut it = head.rsplit(' ');
    it.next()?; // timezone
    it.next()?.parse().ok()
}

/// Newest edit to a project's own files: the top level, ProjectSettings, and one
/// level into its source folders. Never its caches.
fn last_edit(root: &Path, caches: &[&str]) -> i64 {
    let mut newest = 0;
    let mut look = |dir: &Path, skip: &[&str]| {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                if skip.iter().any(|s| s.eq_ignore_ascii_case(&name)) {
                    continue;
                }
                if let Ok(md) = e.metadata() {
                    newest = newest.max(unix(md.last_write_time()));
                }
            }
        }
    };
    let mut skip: Vec<&str> = caches.to_vec();
    skip.extend([".git", "temp", "library", "logs", "obj", "builds", "userSettings"]);
    look(root, &skip);
    for sub in ["ProjectSettings", "Assets", "src", "lib", "Packages", "app"] {
        look(&root.join(sub), &[]);
    }
    newest
}

/// Unity has the project open: its lock file exists and is held.
fn unity_open(root: &Path) -> bool {
    let lock = root.join("Temp").join("UnityLockfile");
    lock.exists() && std::fs::OpenOptions::new().write(true).open(&lock).is_err()
}

fn project_items(pr: &Project, letter: u8, hub: &[(String, i64)]) -> Vec<Item> {
    let mut out = Vec::new();
    let name = pr.root.file_name().map_or_else(|| pr.root.display().to_string(), |n| n.to_string_lossy().into_owned());
    let key = pr.root.to_string_lossy().to_lowercase();
    let caches: Vec<&str> = pr.caches.iter().map(|c| c.0.as_str()).collect();
    let mut base = Item::new(Group::Project, Action::Delete, letter, &name, &pr.root);
    base.kind = pr.kind.into();
    base.hub = hub.iter().find(|h| h.0 == key).map_or(0, |h| h.1);
    base.commit = last_commit(&pr.root);
    base.edit = last_edit(&pr.root, &caches);
    base.locked = pr.kind == "Unity" && unity_open(&pr.root);
    if pr.caches.iter().map(|c| c.1).sum::<u64>() >= 50 << 20 {
        let mut it = base.clone();
        it.what = caches.join(" + ");
        // Never ticked for you: a project is yours to pick.
        it.default_on = false;
        it.targets = pr.caches.iter().map(|(n, b)| Target { path: pr.root.join(n), bytes: *b, ts: 0 }).collect();
        out.push(it);
    }
    if pr.lfs >= 100 << 20 {
        let mut it = base;
        it.group = Group::Lfs;
        it.action = Action::LfsPrune;
        it.what = "Git LFS".into();
        it.default_on = false;
        it.targets.push(Target { path: pr.root.join(".git").join("lfs").join("objects"), bytes: pr.lfs, ts: 0 });
        out.push(it);
    }
    out
}

/// Big folders the scan can't vouch for: listed with their size, never deleted.
/// Starts at the drive's top folders and splits any above REVIEW_SPLIT into its big
/// children, so "Users" becomes "Downloads", "WSL disk" and so on.
fn review_items(letter: u8, dirs: &[(PathBuf, u32, u64)], items: &[Item], vhdx: &[PathBuf]) -> Vec<Item> {
    // Bytes the other groups already account for, by folder.
    let covered: Vec<(&Path, u64)> = items
        .iter()
        .filter(|i| i.group != Group::Review)
        .flat_map(|i| i.targets.iter().map(|t| (t.path.as_path(), t.bytes)))
        .collect();
    let kept = |d: &Path, b: u64| b.saturating_sub(covered.iter().filter(|(p, _)| p.starts_with(d)).map(|c| c.1).sum());
    let children = |d: &Path| -> Vec<(PathBuf, u64)> {
        dirs.iter().filter(|x| x.0.parent() == Some(d)).map(|x| (x.0.clone(), kept(&x.0, x.2))).collect()
    };
    let mut todo: Vec<(PathBuf, u64)> = dirs.iter().filter(|x| x.1 == 1).map(|x| (x.0.clone(), kept(&x.0, x.2))).collect();
    // (folder, bytes, only the files its listed subfolders leave over)
    let mut out: Vec<(PathBuf, u64, bool)> = Vec::new();
    while let Some((d, b)) = todo.pop() {
        let kids: Vec<_> = children(&d).into_iter().filter(|k| k.1 >= REVIEW_MIN).collect();
        if b > REVIEW_SPLIT && !kids.is_empty() {
            let rest = b.saturating_sub(kids.iter().map(|k| k.1).sum());
            if rest >= REVIEW_MIN {
                out.push((d.clone(), rest, true));
            }
            todo.extend(kids);
        } else if b >= REVIEW_MIN {
            out.push((d, b, false));
        }
    }
    out.sort_by_key(|x| std::cmp::Reverse(x.1));
    out.truncate(REVIEW_PER_DRIVE);
    out.into_iter()
        .map(|(d, b, rest)| {
            let wsl = vhdx.iter().any(|v| v.parent() == Some(d.as_path()));
            let mut name = if wsl {
                "WSL disk".to_string()
            } else {
                d.file_name().map_or_else(|| d.display().to_string(), |n| n.to_string_lossy().into_owned())
            };
            if rest {
                name += ", other files";
            }
            let mut it = Item::new(Group::Review, Action::Open, letter, &name, &d);
            let p = d.to_string_lossy().to_lowercase();
            it.note = if wsl {
                "Space freed inside Linux stays taken until the disk is made sparse: wsl --manage <distro> --set-sparse true".into()
            } else if p.contains("\\steamapps\\common\\") {
                format!("{} · Steam game: uninstall it in Steam", d.display())
            } else {
                d.display().to_string()
            };
            it.targets.push(Target { path: d, bytes: b, ts: 0 });
            it
        })
        .collect()
}

// ---------- cleaning ----------

/// Deletes the ticked items and returns the free space gained. Each target is
/// re-checked first: still a plain folder (not a link), its project's marker still
/// beside it and the project not opened or edited since the scan.
pub fn clean(items: &[&Item], codex_days: i64, p: &Progress) -> u64 {
    let drives: Vec<u8> = {
        let mut d: Vec<u8> = items.iter().map(|i| i.drive).collect();
        d.extend([2u8]);
        d.sort_unstable();
        d.dedup();
        d
    };
    let before: Vec<u64> = drives.iter().map(|&d| free_bytes(d)).collect();
    let t = now();
    for it in items {
        if p.stop.load(Relaxed) {
            break;
        }
        match it.action {
            Action::RecycleBin => {
                use windows_sys::Win32::UI::Shell::{SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND};
                p.at(Path::new("Recycle Bin"));
                unsafe { SHEmptyRecycleBinW(null_mut(), std::ptr::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) };
                p.counted[0].fetch_add(it.bytes(t, codex_days), Relaxed);
            }
            Action::LfsPrune => {
                p.at(&it.path);
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                let ok = std::process::Command::new("git")
                    .args(["lfs", "prune"])
                    .current_dir(&it.path)
                    .creation_flags(CREATE_NO_WINDOW)
                    .status()
                    .is_ok_and(|s| s.success());
                if !ok {
                    p.failed.lock().unwrap().push(format!("{} (git lfs prune failed)", it.path.display()));
                }
                p.counted[0].fetch_add(it.bytes(t, codex_days), Relaxed);
            }
            Action::Delete => {
                for target in it.live_targets(t, codex_days) {
                    if !safe_to_delete(it, &target.path) {
                        p.failed.lock().unwrap().push(format!("{} (skipped: changed since the scan)", target.path.display()));
                        continue;
                    }
                    delete(&target.path, if it.min_age > 0 { t - it.min_age } else { i64::MAX }, p);
                }
            }
            Action::Open | Action::Storage => {}
        }
    }
    let after: Vec<u64> = drives.iter().map(|&d| free_bytes(d)).collect();
    after.iter().zip(&before).map(|(a, b)| a.saturating_sub(*b)).sum()
}

/// The re-check before deleting a target: it is still where the scan found it, not a
/// link, and (projects) its marker is still beside it.
fn safe_to_delete(it: &Item, target: &Path) -> bool {
    let Ok(md) = std::fs::symlink_metadata(target) else { return false };
    if is_reparse(&md) {
        return false;
    }
    match it.group {
        Group::Project => {
            target.parent() == Some(it.path.as_path())
                && marker_ok(&it.kind, &it.path)
                // In use since the scan: open now, or committed to or edited after it.
                && !(it.kind == "Unity" && unity_open(&it.path))
                && last_commit(&it.path) <= it.commit
                && last_edit(&it.path, &it.what.split(" + ").collect::<Vec<_>>()) <= it.edit
        }
        // Only inside the places known_places looks, never one of them itself.
        Group::Safe => safe_roots().iter().any(|r| target.starts_with(r) && target != r),
        _ => false,
    }
}

/// Where "Safe to clean" targets may be: %TEMP%, %LOCALAPPDATA%, the package caches
/// in the profile and Codex's sessions.
fn safe_roots() -> Vec<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut r: Vec<PathBuf> = [env("TEMP"), env("LOCALAPPDATA")].into_iter().flatten().collect();
    if let Some(home) = env("USERPROFILE") {
        r.extend([home.join(".gradle"), home.join(".cargo"), home.join(".nuget")]);
    }
    r.push(crate::codex::default_dir().join("sessions"));
    r
}

/// Deletes `path` (files last written before `cut`). Links are removed, never
/// followed. Errors are collected, never retried; read-only files are made writable.
fn delete(path: &Path, cut: i64, p: &Progress) {
    if p.stop.load(Relaxed) {
        return;
    }
    let Ok(md) = std::fs::symlink_metadata(path) else { return };
    let fail = |e: std::io::Error| {
        let mut f = p.failed.lock().unwrap();
        if f.len() < 10_000 {
            f.push(format!("{} ({})", path.display(), e.kind()));
        }
    };
    if is_reparse(&md) {
        // The link itself, not what it points to.
        // A link's metadata isn't is_dir(); its attributes say whether it's a folder link.
        let r = if md.file_attributes() & DIRECTORY != 0 { std::fs::remove_dir(path) } else { std::fs::remove_file(path) };
        if let Err(e) = r {
            fail(e);
        }
        return;
    }
    if md.is_dir() {
        p.at(path);
        if let Ok(rd) = std::fs::read_dir(path) {
            for e in rd.flatten() {
                delete(&e.path(), cut, p);
            }
        }
        // Folders that still hold something (new or locked files) stay, quietly.
        let _ = std::fs::remove_dir(path);
        return;
    }
    if unix(md.last_write_time()) >= cut {
        return;
    }
    let bytes = file_bytes(path, &md);
    let mut r = std::fs::remove_file(path);
    if r.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied) && md.file_attributes() & READONLY != 0 {
        let mut perm = md.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perm.set_readonly(false);
        let _ = std::fs::set_permissions(path, perm);
        r = std::fs::remove_file(path);
    }
    match r {
        Ok(()) => {
            p.counted[0].fetch_add(bytes, Relaxed);
        }
        Err(e) => fail(e),
    }
}

// ---------- the last scan, kept between visits ----------

fn cache_path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Headroom").join("scan.tsv"))
}

fn clean_field(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

fn to_text(r: &Report) -> String {
    let mut s = format!("H\t{}\t{}\t{}\n", r.at, r.took, r.claude_bytes);
    for d in &r.drives {
        s += &format!("D\t{}\t{}\t{}\t{}\t{}\n", d.letter, clean_field(&d.label), d.total, d.free, d.counted);
    }
    for i in &r.items {
        s += &format!(
            "I\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            i.group as u8, i.action as u8, i.drive, i.default_on as u8, clean_field(&i.name), clean_field(&i.note),
            i.kind, clean_field(&i.what), clean_field(&i.path.to_string_lossy()), i.hub, i.commit, i.edit,
            i.locked as u8, i.by_age as u8, i.min_age,
        );
        for t in &i.targets {
            s += &format!("T\t{}\t{}\t{}\n", t.bytes, t.ts, clean_field(&t.path.to_string_lossy()));
        }
    }
    s
}

pub fn save(r: &Report) {
    let Some(path) = cache_path() else { return };
    let _ = std::fs::create_dir_all(path.parent().unwrap());
    let s = to_text(r);
    // Write then rename, so a crash never leaves half a file.
    let tmp = path.with_extension("tmp");
    if std::fs::File::create(&tmp).and_then(|mut f| f.write_all(s.as_bytes())).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

pub fn load() -> Option<Report> {
    let f = std::fs::File::open(cache_path()?).ok()?;
    parse(std::io::BufReader::new(f).lines().map_while(Result::ok))
}

fn parse(lines: impl Iterator<Item = String>) -> Option<Report> {
    let groups = [Group::Safe, Group::Project, Group::Lfs, Group::Review];
    let actions = [Action::Delete, Action::RecycleBin, Action::LfsPrune, Action::Open, Action::Storage];
    let mut r = Report::default();
    for line in lines {
        let f: Vec<&str> = line.split('\t').collect();
        let n = |i: usize| f.get(i).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
        match f[0] {
            "H" => {
                r.at = n(1);
                r.took = n(2);
                r.claude_bytes = n(3) as u64;
            }
            "D" if f.len() >= 6 => r.drives.push(DriveInfo {
                letter: n(1) as u8, label: f[2].into(), total: n(3) as u64, free: n(4) as u64, counted: n(5) as u64,
            }),
            "I" if f.len() >= 16 => r.items.push(Item {
                group: *groups.get(n(1) as usize)?,
                action: *actions.get(n(2) as usize)?,
                drive: n(3) as u8,
                default_on: n(4) == 1,
                name: f[5].into(),
                note: f[6].into(),
                kind: f[7].into(),
                what: f[8].into(),
                path: f[9].into(),
                hub: n(10),
                commit: n(11),
                edit: n(12),
                locked: n(13) == 1,
                by_age: n(14) == 1,
                min_age: n(15),
                targets: Vec::new(),
            }),
            "T" if f.len() >= 4 => r.items.last_mut()?.targets.push(Target { bytes: n(1) as u64, ts: n(2), path: f[3].into() }),
            _ => {}
        }
    }
    (r.at > 0).then_some(r)
}

/// What the last scan says can be cleaned on each drive (by letter index), and when it
/// ran: Safe items, and projects and LFS copies not in use. Re-read only when the
/// scan file changes, since the widget's tooltip asks every few seconds.
pub fn cleanable(idle_days: i64, codex_days: i64) -> Option<(i64, [u64; 26])> {
    thread_local! {
        static LAST: std::cell::RefCell<(Option<std::time::SystemTime>, Option<Report>)> = const { std::cell::RefCell::new((None, None)) };
    }
    let modified = std::fs::metadata(cache_path()?).and_then(|m| m.modified()).ok()?;
    LAST.with(|l| {
        let mut l = l.borrow_mut();
        if l.0 != Some(modified) {
            *l = (Some(modified), load());
        }
        let r = l.1.as_ref()?;
        let t = now();
        let mut by = [0u64; 26];
        for it in &r.items {
            let busy = matches!(it.group, Group::Project | Group::Lfs) && it.in_use(t, idle_days);
            if it.group != Group::Review && !busy {
                by[it.drive as usize % 26] += it.bytes(t, codex_days);
            }
        }
        Some((r.at, by))
    })
}

/// `headroom.exe --scan`: prints what the page would show.
pub fn print_scan() {
    let p = Progress::default();
    let r = scan(&p);
    save(&r);
    let t = now();
    let gb = |b: u64| crate::size_text(b);
    println!("Scanned in {} s", r.took);
    for d in &r.drives {
        println!(
            "{}: {}  {} used of {}, counted {}",
            (b'A' + d.letter) as char, d.label, gb(d.total - d.free), gb(d.total), gb(d.counted)
        );
    }
    for g in [Group::Safe, Group::Project, Group::Lfs, Group::Review] {
        println!("\n== {g:?}");
        let mut v: Vec<&Item> = r.items.iter().filter(|i| i.group == g).collect();
        v.sort_by_key(|i| std::cmp::Reverse(i.bytes(t, 30)));
        for i in v {
            let (a, b) = i.reasons(t);
            let tag = if matches!(g, Group::Project | Group::Lfs) {
                if i.in_use(t, 30) { "IN USE " } else { "unused " }
            } else {
                ""
            };
            println!("{:>9}  {tag}{}  [{}] {}  {}  {a} · {b}", gb(i.bytes(t, 30)), i.name, i.what, i.path.display(), i.note);
        }
    }
    println!("\nClaude Code transcripts (left alone): {}", gb(r.claude_bytes));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        // Not %TEMP%: that is under AppData, where projects are not looked for.
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join(format!("headroom-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn file(p: &Path, bytes: usize) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, vec![0u8; bytes]).unwrap();
    }

    fn walk(root: &Path) -> Found {
        let p = Progress::default();
        let w = Walk { p: &p, letter: 0, found: Mutex::new(Found::default()) };
        w.search(root, 1);
        w.found.into_inner().unwrap()
    }

    #[test]
    fn caches_need_their_marker() {
        let d = tmp("marker");
        // A Unity project: Library is offered.
        std::fs::create_dir_all(d.join("game").join("Assets")).unwrap();
        std::fs::create_dir_all(d.join("game").join("ProjectSettings")).unwrap();
        file(&d.join("game").join("Library").join("a.bin"), 1000);
        // A folder called Library with no project beside it: not a project.
        file(&d.join("photos").join("Library").join("b.jpg"), 1000);
        // A Rust crate with target.
        file(&d.join("tool").join("Cargo.toml"), 10);
        file(&d.join("tool").join("target").join("x"), 500);
        // An installed plugin under a dot folder: its node_modules makes it run.
        file(&d.join(".claude").join("plugin").join("package.json"), 10);
        file(&d.join(".claude").join("plugin").join("node_modules").join("m.js"), 300);
        let f = walk(&d);
        let mut kinds: Vec<_> = f.projects.iter().map(|p| (p.kind, p.caches.clone())).collect();
        kinds.sort();
        assert_eq!(kinds, vec![("Rust", vec![("target".to_string(), 500)]), ("Unity", vec![("Library".to_string(), 1000)])]);
        assert!(marker_ok("Unity", &d.join("game")));
        assert!(!marker_ok("Unity", &d.join("photos")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn junctions_are_not_followed() {
        let d = tmp("junction");
        let outside = tmp("junction-outside");
        file(&outside.join("keep.txt"), 100);
        file(&d.join("app").join("package.json"), 10);
        file(&d.join("app").join("node_modules").join("m.js"), 50);
        let link = d.join("app").join("node_modules").join("linked");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .output()
            .is_ok_and(|o| o.status.success());
        let f = walk(&d);
        assert_eq!(f.projects[0].caches, vec![("node_modules".to_string(), 50)], "the junction's target is not counted");
        let p = Progress::default();
        delete(&d.join("app").join("node_modules"), i64::MAX, &p);
        assert!(outside.join("keep.txt").exists(), "deleting never follows a junction");
        if made {
            assert!(!link.exists(), "the junction itself is removed");
        }
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn in_use_by_hub_commit_edit_or_lock() {
        let now = 1_800_000_000;
        let mut it = Item::new(Group::Project, Action::Delete, 3, "57", Path::new("D:\\g\\57"));
        it.kind = "Unity".into();
        assert!(!it.in_use(now, 30));
        it.hub = now - 10 * DAY;
        assert!(it.in_use(now, 30), "opened in Unity Hub 10 days ago");
        assert!(!it.in_use(now, 7));
        it.hub = 0;
        it.commit = now - 2 * DAY;
        assert!(it.in_use(now, 30));
        it.commit = 0;
        it.locked = true;
        assert!(it.in_use(now, 30));
        it.locked = false;
        it.edit = now - 60 * DAY;
        assert_eq!(it.reasons(now), ("Not in Unity Hub".to_string(), "last edit 8 weeks ago".to_string()));
    }

    #[test]
    fn hub_and_reflog_parse() {
        let hub = r#"{"schema_version":"v1","data":{"D:\\G\\57":{"title":"x","lastModified":1796138047137,"path":"D:\\G\\57","isFavorite":false},"D:\\G\\265":{"path":"D:\\G\\265","lastModified":1700000000000}}}"#;
        let mut got = parse_hub(hub);
        got.sort();
        assert_eq!(got, vec![("d:\\g\\265".to_string(), 1_700_000_000), ("d:\\g\\57".to_string(), 1_796_138_047)]);
        let line = "abc def Some One <a@b.c> 1796100000 +0500\tcommit: Fix things";
        assert_eq!(parse_reflog(line), Some(1_796_100_000));
    }

    #[test]
    fn codex_logs_keep_the_newest_days() {
        let now = 1_800_000_000;
        let mut it = Item::new(Group::Safe, Action::Delete, 2, "Codex", Path::new("C:\\x"));
        it.by_age = true;
        for age in [1, 5, 9, 40] {
            it.targets.push(Target { path: PathBuf::from(format!("C:\\x\\{age}")), bytes: 1, ts: now - age * DAY });
        }
        assert_eq!(it.bytes(now, 30), 1, "only the 40-day-old folder");
        assert_eq!(it.bytes(now, 3), 2, "a 3-day setting is held to the 8-day floor");
    }

    #[test]
    fn delete_rechecks_the_marker() {
        let d = tmp("recheck");
        file(&d.join("crate").join("Cargo.toml"), 10);
        file(&d.join("crate").join("target").join("big"), 1000);
        file(&d.join("crate").join("src").join("main.rs"), 10);
        let mut it = Item::new(Group::Project, Action::Delete, 2, "crate", &d.join("crate"));
        it.kind = "Rust".into();
        it.targets.push(Target { path: d.join("crate").join("target"), bytes: 1000, ts: 0 });
        std::fs::remove_file(d.join("crate").join("Cargo.toml")).unwrap();
        let p = Progress::default();
        clean(&[&it], 30, &p);
        assert!(d.join("crate").join("target").join("big").exists(), "marker gone: nothing deleted");
        file(&d.join("crate").join("Cargo.toml"), 10);
        // Edited after the scan: in use again, so it stays.
        it.what = "target".into();
        it.edit = last_edit(&it.path, &["target"]) - 60;
        clean(&[&it], 30, &Progress::default());
        assert!(d.join("crate").join("target").join("big").exists(), "edited since the scan: nothing deleted");
        it.edit += 60;
        let p = Progress::default();
        clean(&[&it], 30, &p);
        assert!(!d.join("crate").join("target").exists());
        assert!(d.join("crate").join("src").join("main.rs").exists());
        assert_eq!(p.counted[0].load(Relaxed), 1000);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn report_round_trips() {
        let mut it = Item::new(Group::Project, Action::Delete, 3, "224", Path::new("D:\\g\\224"));
        it.kind = "Unity".into();
        it.what = "Library".into();
        it.hub = 5;
        it.targets.push(Target { path: "D:\\g\\224\\Library".into(), bytes: 99, ts: 7 });
        let r = Report {
            at: 1, took: 2, claude_bytes: 3,
            drives: vec![DriveInfo { letter: 3, label: "Work".into(), total: 10, free: 4, counted: 5 }],
            items: vec![it],
        };
        assert_eq!(parse(to_text(&r).lines().map(String::from)), Some(r));
    }

    #[test]
    fn ago_reads_naturally() {
        let now = 1_796_300_000; // early Dec 2026
        assert_eq!(ago(now, now - 3600), "today");
        assert_eq!(ago(now, now - 2 * DAY), "2 days ago");
        assert_eq!(ago(now, now - 49 * DAY), "7 weeks ago");
        assert_eq!(ago(now, 1_754_000_000), "Jul 2025");
    }
}
