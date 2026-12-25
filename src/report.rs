//! Turning a scan report into text, for the clipboard and the command line.

use crate::i18n::Text;
use crate::scan::ScanReport;

/// Builds a plain text version of the report.
///
/// With `blocked_only` the paths that are merely open are left out.
pub fn to_text(report: &ScanReport, t: &Text, blocked_only: bool) -> String {
    let mut text = String::new();
    for root in &report.roots {
        text.push_str(&format!("{}: {}\n", t.report_target, root.display()));
    }
    text.push('\n');
    for entry in &report.entries {
        if blocked_only && !entry.blocking {
            continue;
        }
        let badge = if entry.blocking {
            t.report_blocked
        } else {
            t.report_open
        };
        text.push_str(&format!("\n[{}] {}\n", badge, entry.path.display()));
        for holder in &entry.holders {
            let name = process_name(&holder.name, t);
            text.push_str(&format!("  - {} (PID {})\n", name, holder.pid));
            if let Some(image_path) = &holder.image_path {
                text.push_str(&format!("    {}\n", image_path));
            }
        }
    }
    text
}

/// The display name of a process.
fn process_name<'a>(name: &'a str, t: &Text) -> &'a str {
    if name.is_empty() {
        t.unknown_process
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::to_text;
    use crate::i18n::{Lang, Text};
    use crate::scan::{Holder, PathEntry, ScanReport};
    use std::path::PathBuf;

    fn report() -> ScanReport {
        ScanReport {
            roots: vec![PathBuf::from(r"C:\one")],
            entries: vec![
                PathEntry {
                    path: PathBuf::from(r"C:\one\locked"),
                    blocking: true,
                    exact: true,
                    holders: vec![Holder {
                        pid: 42,
                        name: "app.exe".to_string(),
                        image_path: None,
                    }],
                },
                PathEntry {
                    path: PathBuf::from(r"C:\one\opened"),
                    blocking: false,
                    exact: false,
                    holders: vec![Holder {
                        pid: 43,
                        name: String::new(),
                        image_path: None,
                    }],
                },
            ],
            scanned: 2,
            truncated: false,
            denied: 0,
        }
    }

    #[test]
    fn every_path_is_listed_by_default() {
        let text = to_text(&report(), Text::of(Lang::En), false);
        assert!(text.contains(r"C:\one\locked"));
        assert!(text.contains(r"C:\one\opened"));
        assert!(text.contains("unknown process"));
    }

    #[test]
    fn only_the_blocked_paths_can_be_asked_for() {
        let text = to_text(&report(), Text::of(Lang::En), true);
        assert!(text.contains(r"C:\one\locked"));
        assert!(!text.contains(r"C:\one\opened"));
    }
}
