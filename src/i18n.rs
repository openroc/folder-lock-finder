//! The texts of the interface.
//!
//! The application speaks Chinese and English. Every visible string lives
//! here, so that the two languages can be compared side by side.

use std::path::PathBuf;

use crate::theme::ThemeError;

/// The languages the interface is available in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    /// 简体中文
    Zh,
    /// English
    En,
}

impl Lang {
    /// The language to switch to.
    pub fn other(self) -> Lang {
        match self {
            Lang::Zh => Lang::En,
            Lang::En => Lang::Zh,
        }
    }

    /// The label of the button that switches to the other language.
    pub fn switch_label(self) -> &'static str {
        match self {
            Lang::Zh => "EN",
            Lang::En => "中",
        }
    }

    /// The name of the language, used in the tooltip of the switch button.
    pub fn name(self) -> &'static str {
        match self {
            Lang::Zh => "简体中文",
            Lang::En => "English",
        }
    }

    /// The file the chosen language is remembered in.
    fn settings_path() -> Option<PathBuf> {
        let base = std::env::var_os("APPDATA")?;
        Some(
            PathBuf::from(base)
                .join("folder-lock-finder")
                .join("language.txt"),
        )
    }

    /// Reads the language the user picked last time.
    pub fn load() -> Lang {
        let Some(content) =
            Lang::settings_path().and_then(|path| std::fs::read_to_string(path).ok())
        else {
            return Lang::Zh;
        };
        match content.trim() {
            "en" => Lang::En,
            _ => Lang::Zh,
        }
    }

    /// Remembers the language for the next start.
    pub fn save(self) {
        let Some(path) = Lang::settings_path() else {
            return;
        };
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::write(
            path,
            match self {
                Lang::Zh => "zh",
                Lang::En => "en",
            },
        );
    }
}

/// All the texts of the interface, in one language.
pub struct Text {
    /// The language these texts are in.
    pub lang: Lang,

    // The window.
    pub window_title: &'static str,

    // The header.
    pub pick_folders: &'static str,
    pub copy_result: &'static str,
    pub rescan: &'static str,
    pub language: &'static str,

    // The footer.
    pub admin: &'static str,

    // The empty screen.
    pub drag_here: &'static str,
    pub release_to_check: &'static str,
    pub empty_subtitle: &'static str,
    pub empty_hint: &'static str,

    // The results.
    pub scanning: &'static str,
    pub clear_title: &'static str,
    pub clear_detail: &'static str,
    pub blocking_processes: &'static str,
    pub possible_processes: &'static str,
    /// The colon that follows a label.
    pub colon: &'static str,
    pub openers_header: &'static str,
    pub openers_hint: &'static str,
    pub no_holder: &'static str,
    pub unknown_process: &'static str,

    // The status bar.
    pub truncated: &'static str,
    pub font_warning: &'static str,

    // The report on the clipboard.
    pub report_target: &'static str,
    pub report_blocked: &'static str,
    pub report_open: &'static str,

    // The command line.
    pub cli_program: &'static str,
    pub cli_usage: &'static str,
    pub cli_paths_label: &'static str,
    pub cli_paths: &'static str,
    pub cli_lang: &'static str,
    pub cli_quiet: &'static str,
    pub cli_help: &'static str,
    pub cli_version: &'static str,
}

const ZH: Text = Text {
    lang: Lang::Zh,
    window_title: "文件夹占用查找器",
    pick_folders: "选择文件夹…",
    copy_result: "复制结果",
    rescan: "重新扫描",
    language: "语言",
    admin: "以管理员身份重新启动",
    drag_here: "把文件夹拖到这里",
    release_to_check: "松开鼠标即可检查",
    empty_subtitle: "看看是哪个进程占着它，删不掉的时候用得上",
    empty_hint: "也可以一次拖入多个文件夹，或点左上角的「选择文件夹…」",
    scanning: "正在扫描…",
    clear_title: "没有被占用",
    clear_detail: "这些路径现在都可以正常删除。",
    blocking_processes: "占用进程",
    possible_processes: "可能占用",
    colon: "：",
    openers_header: "仅打开（不阻止删除）",
    openers_hint: "下列进程打开着它，其中至少一个阻止了删除",
    no_holder: "没有查到占用它的进程",
    unknown_process: "未知进程",
    truncated: "目录过大，只检查了一部分",
    font_warning: "警告：找不到中文字体，界面文字可能显示为方块。",
    report_target: "目标",
    report_blocked: "阻塞删除",
    report_open: "仅打开",
    cli_usage: "用法",
    cli_program: "[选项] <路径...>",
    cli_paths_label: "<路径...>",
    cli_paths: "要检查的路径，可以有多个",
    cli_lang: "报告的语言（zh 或 en）",
    cli_quiet: "只输出被占用的路径",
    cli_help: "显示这个帮助",
    cli_version: "显示版本号",
};

const EN: Text = Text {
    lang: Lang::En,
    window_title: "Folder Lock Finder",
    pick_folders: "Choose folders…",
    copy_result: "Copy report",
    rescan: "Rescan",
    language: "Language",
    admin: "Restart as administrator",
    drag_here: "Drop folders here",
    release_to_check: "Release to check",
    empty_subtitle: "Find out which process is holding a folder you cannot delete",
    empty_hint: "You can drop several folders at once, or use “Choose folders…” at the top left",
    scanning: "Scanning…",
    clear_title: "Nothing is holding them",
    clear_detail: "These paths can be deleted right now.",
    blocking_processes: "Blocking processes",
    possible_processes: "Possible holders",
    colon: ": ",
    openers_header: "Open only (does not block deletion)",
    openers_hint: "These processes have it open; at least one of them blocks the deletion",
    no_holder: "No process was found holding it",
    unknown_process: "unknown process",
    truncated: "The directory is too large, only part of it was checked",
    font_warning: "Warning: no Chinese font was found, some text may not show up.",
    report_target: "Target",
    report_blocked: "Blocks deletion",
    report_open: "Open only",
    cli_usage: "Usage",
    cli_program: "[options] <paths...>",
    cli_paths_label: "<paths...>",
    cli_paths: "the paths to check, several are allowed",
    cli_lang: "language of the report (zh or en)",
    cli_quiet: "only print the paths that are blocked",
    cli_help: "show this help",
    cli_version: "show the version",
};

/// Counts a noun, picking the singular or the plural form.
fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("{count} {one}")
    } else {
        format!("{count} {many}")
    }
}

impl Text {
    /// The texts in the given language.
    pub fn of(lang: Lang) -> &'static Text {
        match lang {
            Lang::Zh => &ZH,
            Lang::En => &EN,
        }
    }

    /// The number of targets that were dropped in.
    pub fn targets(&self, count: usize) -> String {
        match self.lang {
            Lang::Zh => format!("目标 {count} 个"),
            Lang::En => plural(count, "target", "targets"),
        }
    }

    /// The number of paths that were checked.
    pub fn scanned(&self, count: usize) -> String {
        match self.lang {
            Lang::Zh => format!("已检查 {count} 个路径"),
            Lang::En => format!("Checked {}", plural(count, "path", "paths")),
        }
    }

    /// The number of paths that could not be looked at.
    pub fn denied(&self, count: usize) -> String {
        match self.lang {
            Lang::Zh => format!("{count} 个无权限"),
            Lang::En => format!("{} without permission", plural(count, "path", "paths")),
        }
    }

    /// The number of paths that are locked.
    pub fn blocked(&self, count: usize) -> String {
        match self.lang {
            Lang::Zh => format!("{count} 个路径被占用，无法删除"),
            Lang::En if count == 1 => "1 path is locked and cannot be deleted".to_string(),
            Lang::En => format!("{count} paths are locked and cannot be deleted"),
        }
    }

    /// The separator between the processes of a summary line.
    pub fn list_separator(&self) -> &'static str {
        match self.lang {
            Lang::Zh => "、",
            Lang::En => ", ",
        }
    }

    /// The message shown when the program cannot ask for administrator rights.
    pub fn admin_error(&self, code: i32) -> String {
        match self.lang {
            Lang::Zh => format!("以管理员身份启动失败（错误码 {code}）"),
            Lang::En => format!("Failed to restart as administrator (error {code})"),
        }
    }

    /// The message shown when the `--lang` option has no value.
    pub fn lang_needs_value(&self) -> String {
        match self.lang {
            Lang::Zh => "--lang 需要一个值（zh 或 en）".to_string(),
            Lang::En => "--lang needs a value (zh or en)".to_string(),
        }
    }

    /// The message shown for an option that does not exist.
    pub fn unknown_option(&self, name: &str) -> String {
        match self.lang {
            Lang::Zh => format!("未知选项：{name}"),
            Lang::En => format!("unknown option: {name}"),
        }
    }

    /// The message shown for a language that does not exist.
    pub fn unknown_language(&self, name: &str) -> String {
        match self.lang {
            Lang::Zh => format!("未知语言：{name}（可用 zh 或 en）"),
            Lang::En => format!("unknown language: {name} (use zh or en)"),
        }
    }

    /// The message shown when `theme.json` beside the executable cannot be used.
    pub fn theme_error(&self, error: ThemeError) -> String {
        match (self.lang, error) {
            (Lang::Zh, ThemeError::TooLarge) => "主题配置未生效：文件过大（> 64 KiB）",
            (Lang::Zh, ThemeError::NotRegularFile) => "主题配置未生效：theme.json 不是普通文件",
            (Lang::Zh, ThemeError::Symlink) => "主题配置未生效：theme.json 是符号链接或重解析点",
            (Lang::Zh, ThemeError::ReadError) => "主题配置未生效：无法读取文件",
            (Lang::Zh, ThemeError::BadJson) => {
                "主题配置未生效：JSON 格式错误（应形如 {\"accent\": \"#ff0000\"}）"
            }
            (Lang::Zh, ThemeError::BadColor(key)) => {
                return format!("主题配置未生效：{key} 的颜色值无效（应为 #rrggbb）");
            }
            (Lang::En, ThemeError::TooLarge) => "Theme not applied: file is too large (> 64 KiB)",
            (Lang::En, ThemeError::NotRegularFile) => {
                "Theme not applied: theme.json is not a regular file"
            }
            (Lang::En, ThemeError::Symlink) => {
                "Theme not applied: theme.json is a symlink or reparse point"
            }
            (Lang::En, ThemeError::ReadError) => "Theme not applied: could not read the file",
            (Lang::En, ThemeError::BadJson) => {
                "Theme not applied: invalid JSON (expected string values such as {\"accent\": \"#ff0000\"})"
            }
            (Lang::En, ThemeError::BadColor(key)) => {
                return format!("Theme not applied: invalid colour for \"{key}\" (expected #rrggbb)");
            }
        }
        .to_string()
    }
}
