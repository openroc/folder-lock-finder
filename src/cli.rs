//! The command line mode: check the given paths, print the report and exit.
//!
//! Without any path the program opens its window instead.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::console;
use crate::i18n::{Lang, Text};
use crate::report;
use crate::scan::{self, ScanReport};

/// The name of the program, shown in the usage text.
const PROGRAM: &str = "folder-lock-finder";

/// What the command line asks the program to do.
pub enum Action {
    /// Open the window.
    Gui {
        /// A language given on the command line overrides the stored one.
        lang: Option<Lang>,
    },
    /// Check the given paths and print the report.
    Report {
        /// The paths to check.
        targets: Vec<PathBuf>,
        /// The language of the report.
        lang: Lang,
        /// Only print the paths that are blocked.
        quiet: bool,
    },
    /// Print the usage text.
    Help {
        /// The language of the usage text.
        lang: Lang,
    },
    /// Print the version.
    Version,
}

/// Reads the command line.
///
/// Returns an error message when the arguments make no sense.
pub fn parse(args: Vec<OsString>) -> Result<Action, String> {
    let mut targets: Vec<PathBuf> = Vec::new();
    let mut lang = None;
    let mut quiet = false;
    let mut paths_only = false;

    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy().into_owned();
        if paths_only {
            targets.push(PathBuf::from(arg));
            continue;
        }
        match text.as_str() {
            "--" => paths_only = true,
            "-h" | "--help" => {
                return Ok(Action::Help {
                    lang: lang.unwrap_or_else(lang_or_stored),
                })
            }
            "-V" | "--version" => return Ok(Action::Version),
            "-q" | "--quiet" => quiet = true,
            "--lang" => {
                let value = args
                    .next()
                    .ok_or_else(|| Text::of(lang_or_stored()).lang_needs_value())?;
                lang = Some(parse_lang(&value.to_string_lossy())?);
            }
            other if other.starts_with("--lang=") => {
                lang = Some(parse_lang(&other["--lang=".len()..])?);
            }
            other if other.starts_with('-') && other.len() > 1 => {
                return Err(Text::of(lang_or_stored()).unknown_option(other));
            }
            _ => targets.push(PathBuf::from(arg)),
        }
    }

    if targets.is_empty() {
        Ok(Action::Gui { lang })
    } else {
        Ok(Action::Report {
            targets,
            lang: lang.unwrap_or_else(lang_or_stored),
            quiet,
        })
    }
}

/// Checks the targets and prints the report. Returns the exit code.
pub fn run(targets: &[PathBuf], lang: Lang, quiet: bool) -> i32 {
    let t = Text::of(lang);
    let report = scan::scan(targets);
    let blocked = report.entries.iter().filter(|entry| entry.blocking).count();

    let mut out = report::to_text(&report, t, quiet);
    out.push_str(&summary(&report, blocked, t));
    console::write(console::STDOUT, &out);

    if blocked > 0 {
        1
    } else {
        0
    }
}

/// The last line of the report: what was checked and what was found.
fn summary(report: &ScanReport, blocked: usize, t: &Text) -> String {
    let mut parts = vec![t.scanned(report.scanned)];
    if report.denied > 0 {
        parts.push(t.denied(report.denied));
    }
    if report.truncated {
        parts.push(t.truncated.to_string());
    }
    if blocked > 0 {
        parts.push(t.blocked(blocked));
    }
    format!("{}\n", parts.join(" · "))
}

/// The usage text, in the given language.
pub fn usage(t: &Text) -> String {
    let options = [
        (t.cli_paths_label, t.cli_paths),
        ("--lang zh|en", t.cli_lang),
        ("-q, --quiet", t.cli_quiet),
        ("-h, --help", t.cli_help),
        ("-V, --version", t.cli_version),
    ];
    let mut text = format!("{PROGRAM} {}\n\n{}\n", t.cli_program, t.cli_usage);
    for (label, description) in options {
        let padding = 18usize.saturating_sub(width(label));
        text.push_str(&format!("  {label}{}{description}\n", " ".repeat(padding)));
    }
    text
}

/// The width of a text on the screen, counting Chinese characters twice.
fn width(text: &str) -> usize {
    text.chars()
        .map(|c| {
            if ('\u{2e80}'..='\u{9fff}').contains(&c) {
                2
            } else {
                1
            }
        })
        .sum()
}

/// Parses the value of the `--lang` option.
fn parse_lang(value: &str) -> Result<Lang, String> {
    match value.to_ascii_lowercase().as_str() {
        "zh" | "zh-cn" | "cn" => Ok(Lang::Zh),
        "en" | "en-us" => Ok(Lang::En),
        other => Err(Text::of(lang_or_stored()).unknown_language(other)),
    }
}

/// The language that was stored by the last use of the program.
fn lang_or_stored() -> Lang {
    Lang::load()
}

#[cfg(test)]
mod tests {
    use super::{parse, Action};
    use crate::i18n::Lang;
    use std::ffi::OsString;
    use std::path::PathBuf;

    fn args(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    #[test]
    fn without_paths_the_window_opens() {
        match parse(args(&[])).unwrap() {
            Action::Gui { lang } => assert!(lang.is_none()),
            _ => panic!("the window should open"),
        }
    }

    #[test]
    fn paths_are_checked() {
        match parse(args(&[r"C:\one", r"C:\two"])).unwrap() {
            Action::Report { targets, quiet, .. } => {
                assert_eq!(
                    targets,
                    vec![PathBuf::from(r"C:\one"), PathBuf::from(r"C:\two")]
                );
                assert!(!quiet);
            }
            _ => panic!("the paths should be checked"),
        }
    }

    #[test]
    fn the_language_can_be_chosen() {
        match parse(args(&["--lang", "en", r"C:\one"])).unwrap() {
            Action::Report { lang, .. } => assert_eq!(lang, Lang::En),
            _ => panic!("the paths should be checked"),
        }
        match parse(args(&["--lang=zh", r"C:\one"])).unwrap() {
            Action::Report { lang, .. } => assert_eq!(lang, Lang::Zh),
            _ => panic!("the paths should be checked"),
        }
    }

    #[test]
    fn quiet_only_reports_the_blocked_paths() {
        match parse(args(&["-q", r"C:\one"])).unwrap() {
            Action::Report { quiet, .. } => assert!(quiet),
            _ => panic!("the paths should be checked"),
        }
    }

    #[test]
    fn options_after_a_dash_dash_are_paths() {
        match parse(args(&["--", "-weird"])).unwrap() {
            Action::Report { targets, .. } => assert_eq!(targets, vec![PathBuf::from("-weird")]),
            _ => panic!("the paths should be checked"),
        }
    }

    #[test]
    fn broken_arguments_are_rejected() {
        assert!(parse(args(&["--nope", r"C:\one"])).is_err());
        assert!(parse(args(&["--lang", "fr"])).is_err());
        assert!(parse(args(&["--lang"])).is_err());
    }
}
