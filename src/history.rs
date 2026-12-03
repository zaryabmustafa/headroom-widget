//! Usage history: the widget appends each successful fetch to
//! `%LOCALAPPDATA%\Headroom\usage.log`; the Headroom window reads it to draw
//! current numbers and how they got there. One line per fetch, tab-separated:
//! `unix kind dir label five% five-reset week% week-reset fable% fable-reset has-five from-log`,
//! empty fields for numbers a response didn't carry.

use crate::api::{Limit, Usage};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

/// Lines older than this are dropped when the file is trimmed (a weekly window plus a day).
const KEEP_SECS: i64 = 8 * 86_400;
/// Trim once the file grows past this.
const TRIM_BYTES: u64 = 512 * 1024;

pub struct Record {
    pub t: i64,
    pub label: String,
    pub usage: Usage,
}

fn path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join("Headroom").join("usage.log"))
}

fn limit_fields(l: Option<Limit>) -> String {
    match l {
        Some(l) => format!("{:.1}\t{}", l.percent, l.resets_at.map_or(String::new(), |r| r.to_string())),
        None => "\t".into(),
    }
}

fn line(t: i64, kind: u8, dir: &str, label: &str, u: &Usage) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    format!(
        "{t}\t{kind}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
        clean(dir),
        clean(label),
        limit_fields(u.five_hour),
        limit_fields(u.weekly),
        limit_fields(u.fable),
        u.has_five_hour as u8,
        u.from_log as u8
    )
}

/// Records one fetch. Errors are ignored: history is a nicety, never a reason to fail.
pub fn append(t: i64, kind: u8, dir: &str, label: &str, u: &Usage) {
    let Some(p) = path() else { return };
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > TRIM_BYTES) {
        let keep: String = std::fs::read_to_string(&p)
            .unwrap_or_default()
            .lines()
            .filter(|l| l.split('\t').next().and_then(|t0| t0.parse::<i64>().ok()).is_some_and(|t0| t - t0 < KEEP_SECS))
            .map(|l| format!("{l}\n"))
            .collect();
        let _ = std::fs::write(&p, keep);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = f.write_all(line(t, kind, dir, label, u).as_bytes());
    }
}

fn parse(l: &str) -> Option<(u8, String, Record)> {
    let f: Vec<&str> = l.split('\t').collect();
    if f.len() < 12 {
        return None;
    }
    let lim = |p: &str, r: &str| p.parse::<f64>().ok().map(|percent| Limit { percent, resets_at: r.parse().ok() });
    let usage = Usage {
        five_hour: lim(f[4], f[5]),
        weekly: lim(f[6], f[7]),
        fable: lim(f[8], f[9]),
        has_five_hour: f[10] == "1",
        from_log: f[11] == "1",
    };
    Some((f[1].parse().ok()?, f[2].to_string(), Record { t: f[0].parse().ok()?, label: f[3].to_string(), usage }))
}

/// Every record, by (provider kind, account folder), oldest first.
pub fn read() -> BTreeMap<(u8, String), Vec<Record>> {
    let mut out: BTreeMap<(u8, String), Vec<Record>> = BTreeMap::new();
    let text = path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    for (kind, dir, r) in text.lines().filter_map(parse) {
        out.entry((kind, dir.to_lowercase())).or_default().push(r);
    }
    out
}

/// When the log last changed, to re-read it only then.
pub fn modified() -> Option<std::time::SystemTime> {
    std::fs::metadata(path()?).ok()?.modified().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_round_trips() {
        let u = Usage {
            five_hour: Some(Limit { percent: 42.0, resets_at: Some(1_800_000_000) }),
            has_five_hour: true,
            weekly: Some(Limit { percent: 78.5, resets_at: None }),
            fable: None,
            from_log: false,
        };
        let l = line(1_799_990_000, 1, "C:\\Users\\a\\.codex", "me@x\tbad", &u);
        let (kind, dir, r) = parse(l.trim_end_matches('\n')).unwrap();
        assert_eq!((kind, dir.as_str(), r.t, r.label.as_str()), (1, "C:\\Users\\a\\.codex", 1_799_990_000, "me@x bad"));
        assert_eq!(r.usage.five_hour.map(|l| (l.percent, l.resets_at)), Some((42.0, Some(1_800_000_000))));
        assert_eq!(r.usage.weekly.map(|l| (l.percent, l.resets_at)), Some((78.5, None)));
        assert!(r.usage.fable.is_none() && r.usage.has_five_hour && !r.usage.from_log);
    }
}
