//! Building the PowerShell script that stops the processes holding the paths.
//!
//! The script is only a suggestion: the user reads it, copies it and runs it
//! as administrator if that is needed. Nothing is stopped from inside the
//! program itself.

use std::collections::BTreeMap;
use std::path::Path;

use crate::i18n::Text;
use crate::scan::{Holder, ScanReport};

/// Processes the system cannot do without, so they are never stopped.
const PROTECTED: &[&str] = &[
    "system",
    "registry",
    "memory compression",
    "secure system",
    "csrss",
    "wininit",
    "winlogon",
    "services",
    "lsass",
    "lsaiso",
    "smss",
];

/// Whether there is anything at all the script could stop.
pub fn has_targets(report: &ScanReport) -> bool {
    let (blockers, possible) = collect(report);
    !blockers.is_empty() || !possible.is_empty()
}

/// Builds the PowerShell script that stops the holding processes.
///
/// The script only stops processes; it never deletes anything.
pub fn to_script(report: &ScanReport, t: &Text) -> String {
    let (blockers, possible) = collect(report);
    let mut script = String::new();
    script.push_str(&format!("# {}\n", t.script_generated));
    script.push_str(&format!("# {}\n", t.script_purpose));
    script.push_str(&format!("# {}\n", t.script_admin));
    script.push_str(&format!("# {}\n", t.script_warning));
    script.push_str(&format!("# {}\n", t.script_note));
    script.push('\n');
    script.push_str("$ErrorActionPreference = 'Continue'\n");
    script.push('\n');

    script.push_str(&format!("# {}\n", t.script_paths));
    for root in &report.roots {
        script.push_str(&format!("#   {}\n", root.display()));
    }
    script.push('\n');

    script.push_str(&format!("# {}\n", t.script_blockers));
    push_list(&mut script, "$blockers", &blockers);
    script.push('\n');
    script.push_str(&format!("# {}\n", t.script_possible));
    push_list(&mut script, "$possible", &possible);
    script.push('\n');

    script.push_str("foreach ($t in ($blockers + $possible)) {\n");
    script.push_str("    if ($t.Id -eq $PID) { continue }\n");
    script.push_str("    $p = Get-Process -Id $t.Id -ErrorAction SilentlyContinue\n");
    script.push_str("    if ($null -eq $p) { continue }\n");
    script.push_str(
        "    if ($t.Name -and ($p.ProcessName -ne ($t.Name -replace '\\.exe$', ''))) {\n",
    );
    script.push_str(&format!(
        "        Write-Warning (\"{}\" -f $t.Id, $p.ProcessName)\n",
        t.script_skipped
    ));
    script.push_str("        continue\n");
    script.push_str("    }\n");
    script.push_str("    Stop-Process -Id $t.Id -Force -ErrorAction SilentlyContinue\n");
    script.push_str("    Write-Host (\"-> \" + $t.Name)\n");
    script.push_str("}\n");
    script
}

/// Writes the processes of one group into a PowerShell array.
fn push_list(script: &mut String, name: &str, processes: &BTreeMap<u32, String>) {
    script.push_str(&format!("{name} = @(\n"));
    for (pid, exe) in processes {
        script.push_str(&format!(
            "    @{{ Id = {pid}; Name = '{}' }}\n",
            exe.replace('\'', "''")
        ));
    }
    script.push_str(")\n");
}

/// Collects the processes to stop, split into confirmed blockers and possible
/// ones.
fn collect(report: &ScanReport) -> (BTreeMap<u32, String>, BTreeMap<u32, String>) {
    let mut blockers = BTreeMap::new();
    let mut possible = BTreeMap::new();
    for entry in report.entries.iter().filter(|entry| entry.blocking) {
        for holder in &entry.holders {
            // The idle process and the kernel itself are never touched.
            if holder.pid == 0 || holder.pid == 4 {
                continue;
            }
            if protected(holder) {
                continue;
            }
            let exe = exe_file(holder);
            let list = if entry.exact {
                &mut blockers
            } else {
                &mut possible
            };
            list.entry(holder.pid).or_insert(exe);
        }
    }
    // A process that blocks one path for sure blocks all of them.
    for pid in blockers.keys() {
        possible.remove(pid);
    }
    (blockers, possible)
}

/// Whether the process is one of the few that must never be stopped.
fn protected(holder: &Holder) -> bool {
    let raw = holder.name.trim().to_ascii_lowercase();
    if PROTECTED.contains(&raw.as_str()) {
        return true;
    }
    match base_name(holder) {
        Some(base) => PROTECTED.contains(&base.to_ascii_lowercase().as_str()),
        None => false,
    }
}

/// The name of the executable of a process, used to make sure the id still
/// belongs to the same program when the script runs.
fn exe_file(holder: &Holder) -> String {
    let raw = holder.name.trim();
    if is_exe_name(raw) {
        return raw.to_string();
    }
    if let Some(image_path) = &holder.image_path {
        if let Some(name) = Path::new(image_path).file_name() {
            let name = name.to_string_lossy();
            if is_exe_name(&name) {
                return name.to_string();
            }
        }
    }
    String::new()
}

/// The name of the executable without the extension.
fn base_name(holder: &Holder) -> Option<String> {
    let exe = exe_file(holder);
    if exe.is_empty() {
        return None;
    }
    Some(exe[..exe.len() - 4].to_string())
}

/// Whether the name looks like the name of an executable.
fn is_exe_name(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".exe")
}

#[cfg(test)]
mod tests {
    use super::{has_targets, to_script};
    use crate::i18n::{Lang, Text};
    use crate::scan::{Holder, PathEntry, ScanReport};
    use std::path::PathBuf;

    fn holder(pid: u32, name: &str) -> Holder {
        Holder {
            pid,
            name: name.to_string(),
            image_path: None,
        }
    }

    fn report(entries: Vec<PathEntry>) -> ScanReport {
        ScanReport {
            roots: vec![PathBuf::from(r"C:\one")],
            entries,
            scanned: 1,
            truncated: false,
            denied: 0,
        }
    }

    fn blocked(exact: bool, holders: Vec<Holder>) -> PathEntry {
        PathEntry {
            path: PathBuf::from(r"C:\one\locked"),
            blocking: true,
            exact,
            holders,
        }
    }

    #[test]
    fn the_script_stops_the_blocking_processes() {
        let report = report(vec![blocked(true, vec![holder(42, "app.exe")])]);
        let script = to_script(&report, Text::of(Lang::En));
        assert!(script.contains("Id = 42"));
        assert!(script.contains("Name = 'app.exe'"));
        assert!(script.contains("Stop-Process -Id $t.Id -Force"));
    }

    #[test]
    fn processes_that_only_have_a_path_open_are_left_alone() {
        let report = report(vec![PathEntry {
            path: PathBuf::from(r"C:\one\opened"),
            blocking: false,
            exact: false,
            holders: vec![holder(43, "editor.exe")],
        }]);
        assert!(!has_targets(&report));
        assert!(!to_script(&report, Text::of(Lang::En)).contains("Id = 43"));
    }

    #[test]
    fn confirmed_blockers_are_kept_apart_from_possible_ones() {
        let report = report(vec![
            blocked(true, vec![holder(42, "app.exe")]),
            blocked(false, vec![holder(43, "explorer.exe")]),
        ]);
        let script = to_script(&report, Text::of(Lang::En));
        let blockers = script.find("$blockers = @(").unwrap();
        let possible = script.find("$possible = @(").unwrap();
        assert!(blockers < possible);
        assert!(script[blockers..possible].contains("Id = 42"));
        assert!(script[possible..].contains("Id = 43"));
    }

    #[test]
    fn a_process_is_listed_only_once() {
        let report = report(vec![
            blocked(true, vec![holder(42, "app.exe"), holder(42, "app.exe")]),
            blocked(false, vec![holder(42, "app.exe")]),
        ]);
        let script = to_script(&report, Text::of(Lang::En));
        assert_eq!(script.matches("Id = 42").count(), 1);
    }

    #[test]
    fn the_system_processes_are_never_stopped() {
        let report = report(vec![blocked(
            true,
            vec![
                holder(0, "System"),
                holder(4, "System"),
                holder(42, "app.exe"),
            ],
        )]);
        let script = to_script(&report, Text::of(Lang::En));
        assert!(!script.contains("Id = 0;"));
        assert!(!script.contains("Id = 4;"));
        assert!(script.contains("Id = 42;"));
    }

    #[test]
    fn the_critical_processes_are_never_stopped() {
        let report = report(vec![blocked(
            true,
            vec![holder(42, "csrss.exe"), holder(43, "lsass.exe")],
        )]);
        let script = to_script(&report, Text::of(Lang::En));
        assert!(!script.contains("Id = 42"));
        assert!(!script.contains("Id = 43"));
        assert!(!has_targets(&report));
    }

    #[test]
    fn the_name_is_only_used_when_it_is_an_executable() {
        let mut holder = holder(42, "Windows Terminal");
        holder.image_path = Some(r"C:\Windows\System32\cmd.exe".to_string());
        let report = report(vec![blocked(true, vec![holder])]);
        let script = to_script(&report, Text::of(Lang::En));
        assert!(script.contains("Name = 'cmd.exe'"));
    }

    #[test]
    fn the_script_follows_the_language_of_the_interface() {
        let report = report(vec![blocked(true, vec![holder(42, "app.exe")])]);
        let english = to_script(&report, Text::of(Lang::En));
        let chinese = to_script(&report, Text::of(Lang::Zh));
        assert!(english.contains("known to block the deletion"));
        assert!(chinese.contains("确认阻止删除的进程"));
        assert!(!english.contains("确认阻止删除的进程"));
    }

    #[test]
    fn the_script_does_not_stop_its_own_shell() {
        let report = report(vec![blocked(true, vec![holder(42, "app.exe")])]);
        let script = to_script(&report, Text::of(Lang::En));
        assert!(script.contains("if ($t.Id -eq $PID) { continue }"));
    }

    #[test]
    fn the_script_never_deletes_anything() {
        let report = report(vec![blocked(true, vec![holder(42, "app.exe")])]);
        let script = to_script(&report, Text::of(Lang::En));
        assert!(!script.contains("Remove-Item"));
        assert!(!script.contains("rmdir"));
    }
}
