//! Walks a directory tree and works out which paths other processes hold.

use std::collections::{HashMap, HashSet};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::procs;
use crate::win::{self, DeleteProbe};

/// How deep below the target the recursive walk goes.
const MAX_DEPTH: usize = 16;
/// Upper bound on the number of paths examined.
const MAX_ENTRIES: usize = 50_000;

const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// A process that holds a path open.
pub struct Holder {
    pub pid: u32,
    pub name: String,
    pub image_path: Option<String>,
}

/// A path that some process has open.
pub struct PathEntry {
    pub path: PathBuf,
    /// `true` when the path is genuinely blocked from being deleted.
    pub blocking: bool,
    /// `true` when `holders` is the exact set of blockers. When it is `false`
    /// the list is a candidate list that may contain processes which do not
    /// actually block deletion.
    pub exact: bool,
    pub holders: Vec<Holder>,
}

/// The result of scanning one or more target paths.
pub struct ScanReport {
    pub entries: Vec<PathEntry>,
    /// The targets that were scanned.
    pub roots: Vec<PathBuf>,
    /// Number of paths that were probed.
    pub scanned: usize,
    /// Set when the tree was larger than [`MAX_ENTRIES`].
    pub truncated: bool,
    /// Paths we could not judge because we lack delete permission.
    pub denied: usize,
}

/// Scans every target and everything below it for paths that are held by other
/// processes.
///
/// Targets that are already covered by another target are skipped, so dropping
/// a folder together with a file inside it does not report the file twice.
pub fn scan(roots: &[PathBuf]) -> ScanReport {
    let mut report = ScanReport {
        roots: roots.to_vec(),
        entries: Vec::new(),
        scanned: 0,
        truncated: false,
        denied: 0,
    };

    let names = procs::process_names();
    let self_pid = std::process::id();
    let mut seen: HashSet<PathBuf> = HashSet::new();

    for root in targets(roots) {
        let paths = collect_paths(root, &mut report.truncated);
        let mut root_probe = None;
        for (path, is_dir) in paths {
            report.scanned += 1;
            let probe = win::probe_delete(&path, is_dir);
            if path == *root {
                root_probe = Some(probe);
            }
            match probe {
                DeleteProbe::Locked => {
                    if !seen.insert(path.clone()) {
                        continue;
                    }
                    let (holders, exact) = holders(&path, is_dir, &names, self_pid);
                    report.entries.push(PathEntry {
                        path,
                        blocking: true,
                        exact,
                        holders,
                    });
                }
                DeleteProbe::Denied => report.denied += 1,
                _ => {}
            }
        }

        // The target itself is always listed, so the user can see who has it
        // open even when nothing is actually blocked. Access-denied roots are
        // already counted above and should not be shown as "open only".
        if matches!(root_probe, Some(DeleteProbe::Open)) && seen.insert(root.clone()) {
            let root_meta = std::fs::symlink_metadata(root).ok();
            let root_is_dir = root_meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let (holders, exact) = holders(root, root_is_dir, &names, self_pid);
            if !holders.is_empty() {
                report.entries.push(PathEntry {
                    path: root.to_path_buf(),
                    blocking: false,
                    exact,
                    holders,
                });
            }
        }
    }

    report
}

/// Picks the targets that actually need to be walked.
///
/// Duplicates are dropped, and a target that already lies inside another target
/// is skipped, so dropping a folder together with a file inside it does not
/// report the file twice. Shorter paths come first so that a parent folder is
/// always preferred over the files inside it.
fn targets(roots: &[PathBuf]) -> Vec<&PathBuf> {
    let mut sorted: Vec<&PathBuf> = roots.iter().collect();
    sorted.sort_by_key(|root| root.components().count());

    let mut targets: Vec<&PathBuf> = Vec::new();
    for root in sorted {
        if targets
            .iter()
            .any(|kept| is_inside_or_same(root, kept.as_path()))
        {
            continue;
        }
        targets.push(root);
    }
    targets
}

/// Windows paths are case-insensitive, but `Path::starts_with` is not.
fn is_inside_or_same(path: &Path, parent: &Path) -> bool {
    let path = path.to_string_lossy().to_lowercase();
    let parent = parent.to_string_lossy().to_lowercase();
    path == parent
        || (parent.ends_with('\\') && path.starts_with(&parent))
        || (path.len() > parent.len()
            && path.starts_with(&parent)
            && path.as_bytes()[parent.len()] == b'\\')
}

/// Collects the target and all of its descendants, skipping reparse points.
fn collect_paths(root: &Path, truncated: &mut bool) -> Vec<(PathBuf, bool)> {
    let mut paths = Vec::new();
    let root_meta = std::fs::symlink_metadata(root).ok();
    let root_attrs = root_meta.as_ref().map(|m| m.file_attributes()).unwrap_or(0);
    let root_is_dir = root_meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
    let root_is_reparse = root_attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0;
    paths.push((root.to_path_buf(), root_is_dir));

    // Only walk inside a real directory. Reparse points (junctions/symlinks)
    // are probed but not descended into, so the scan stays inside the tree.
    let mut queue: Vec<(PathBuf, usize)> = Vec::new();
    if root_is_dir && !root_is_reparse {
        queue.push((root.to_path_buf(), 0));
    }
    while let Some((dir, depth)) = queue.pop() {
        if depth >= MAX_DEPTH {
            continue;
        }
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            if paths.len() >= MAX_ENTRIES {
                *truncated = true;
                return paths;
            }
            let metadata = match std::fs::symlink_metadata(entry.path()) {
                Ok(metadata) => metadata,
                Err(_) => continue,
            };
            let attributes = metadata.file_attributes();
            if attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                // Skip junctions and symlinks so the walk stays inside the tree.
                continue;
            }
            let is_dir = attributes & FILE_ATTRIBUTE_DIRECTORY != 0;
            let path = entry.path();
            paths.push((path.clone(), is_dir));
            if is_dir {
                queue.push((path, depth + 1));
            }
        }
    }
    paths
}

/// Resolves the processes holding `path` open.
///
/// For files Restart Manager names exactly the processes that block deletion.
/// For directories it cannot be used, so we fall back to listing every process
/// that has the path open, which is a superset of the actual blockers.
fn holders(
    path: &Path,
    is_dir: bool,
    names: &HashMap<u32, String>,
    self_pid: u32,
) -> (Vec<Holder>, bool) {
    if !is_dir {
        if let Some(blockers) = win::rm_blockers(path) {
            if !blockers.is_empty() {
                let holders = blockers
                    .into_iter()
                    .filter(|b| b.pid != self_pid)
                    .map(|b| Holder {
                        pid: b.pid,
                        name: names
                            .get(&b.pid)
                            .cloned()
                            .unwrap_or_else(|| b.app_name.clone()),
                        image_path: procs::image_path(b.pid),
                    })
                    .collect();
                return (holders, true);
            }
        }
    }

    let mut pids = win::pids_using_file(path, is_dir);
    pids.retain(|&pid| pid != self_pid);
    pids.sort_unstable();
    pids.dedup();
    let holders = pids
        .into_iter()
        .map(|pid| Holder {
            pid,
            name: names.get(&pid).cloned().unwrap_or_default(),
            image_path: procs::image_path(pid),
        })
        .collect();
    (holders, false)
}

#[cfg(test)]
mod tests {
    use super::targets;
    use std::path::PathBuf;

    #[test]
    fn targets_covered_by_another_target_are_dropped() {
        let roots = vec![
            PathBuf::from(r"C:\a"),
            PathBuf::from(r"C:\a\b"),
            PathBuf::from(r"C:\a"),
            PathBuf::from(r"C:\c"),
        ];
        let kept: Vec<PathBuf> = targets(&roots)
            .iter()
            .map(|path| path.to_path_buf())
            .collect();
        assert_eq!(
            kept,
            vec![PathBuf::from(r"C:\a"), PathBuf::from(r"C:\c")],
            "a target inside another target should not be scanned twice"
        );
    }

    #[test]
    fn covered_targets_ignore_case() {
        let roots = vec![
            PathBuf::from(r"C:\A"),
            PathBuf::from(r"c:\a\b"),
            PathBuf::from(r"C:\ab"),
        ];
        let kept: Vec<PathBuf> = targets(&roots)
            .iter()
            .map(|path| path.to_path_buf())
            .collect();
        assert_eq!(
            kept,
            vec![PathBuf::from(r"C:\A"), PathBuf::from(r"C:\ab")],
            "a nested path with different casing should still be dropped"
        );
    }
}
