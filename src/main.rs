#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

use eframe::egui;
use folder_lock_finder::cli;
use folder_lock_finder::console;
use folder_lock_finder::i18n::{Lang, Text};
use folder_lock_finder::killscript;
use folder_lock_finder::report;
use folder_lock_finder::scan::{self, ScanReport};
use folder_lock_finder::theme::{self, Theme, ThemeError};
use folder_lock_finder::win;

enum Message {
    Done(Box<ScanReport>),
    Failed(String),
}

struct App {
    targets: Vec<PathBuf>,
    report: Option<Box<ScanReport>>,
    error: Option<String>,
    /// A transient message that does not replace the scan result.
    notice: Option<String>,
    scanning: bool,
    rx: Option<Receiver<Message>>,
    elevated: bool,
    /// Whether Chinese text can be rendered, checked once after startup.
    cjk_ok: Option<bool>,
    /// The application icon, shown on the empty screen.
    icon: egui::TextureHandle,
    /// The language of the interface.
    lang: Lang,
    /// The title the window was last given, so it is only set when it changes.
    applied_title: Option<String>,
    /// The colours from `theme.json` beside the executable, or the defaults.
    theme: Theme,
    /// Why `theme.json` was not applied, if there was a problem.
    theme_error: Option<ThemeError>,
    /// The PowerShell script that stops the holding processes, if it was made.
    script: Option<String>,
    /// Whether the window showing the script is open.
    script_open: bool,
    /// Whether the script was copied to the clipboard.
    script_copied: bool,
}

impl App {
    fn new(ctx: &egui::Context, lang: Lang) -> Self {
        let (theme, theme_error) = theme::load();
        Self {
            targets: Vec::new(),
            report: None,
            error: None,
            notice: None,
            scanning: false,
            rx: None,
            elevated: win::is_elevated(),
            cjk_ok: None,
            icon: load_icon(ctx),
            lang,
            applied_title: None,
            theme,
            theme_error,
            script: None,
            script_open: false,
            script_copied: false,
        }
    }

    /// Starts a scan in the background so the window stays responsive.
    fn start_scan(&mut self, targets: Vec<PathBuf>) {
        if targets.is_empty() {
            return;
        }
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.targets = targets.clone();
        self.report = None;
        self.error = None;
        self.notice = None;
        self.scanning = true;
        // The old script refers to processes of the previous scan.
        self.script = None;
        self.script_open = false;
        self.script_copied = false;
        let lang = self.lang;
        std::thread::spawn(move || {
            let outcome =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scan::scan(&targets)))
                    .map_err(|_| match lang {
                        Lang::Zh => "扫描时发生内部错误".to_string(),
                        Lang::En => "an internal error happened while scanning".to_string(),
                    });
            let message = match outcome {
                Ok(report) => Message::Done(Box::new(report)),
                Err(error) => Message::Failed(error),
            };
            let _ = tx.send(message);
        });
    }

    /// Picks up the result of a finished scan.
    fn poll(&mut self) {
        let mut finished = None;
        if let Some(rx) = &self.rx {
            while let Ok(message) = rx.try_recv() {
                finished = Some(match message {
                    Message::Done(report) => Ok(report),
                    Message::Failed(error) => Err(error),
                });
            }
        }
        if let Some(result) = finished {
            self.scanning = false;
            match result {
                Ok(report) => self.report = Some(report),
                Err(error) => self.error = Some(error),
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll();
        let ctx = ui.ctx().clone();
        let t = Text::of(self.lang);

        // Keep the window title in step with the language.
        if self.applied_title.as_deref() != Some(t.window_title) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(t.window_title.to_string()));
            self.applied_title = Some(t.window_title.to_string());
        }

        if self.cjk_ok.is_none() {
            self.cjk_ok =
                Some(ctx.fonts_mut(|f| f.has_glyph(&egui::FontId::proportional(14.0), '文')));
        }

        // Dropped paths are delivered for a single frame only.
        let dropped = take_dropped(&ctx);
        if !dropped.is_empty() {
            self.start_scan(dropped);
        }
        // Something is being dragged over the window.
        let dragging = ctx.input(|i| !i.raw.hovered_files.is_empty());

        self.header(ui);
        self.footer(ui);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(egui::Margin::symmetric(20, 16)),
            )
            .show(ui, |ui| {
                if let Some(reason) = self.theme_error {
                    notice_card(ui, ui.visuals().error_fg_color, &t.theme_error(reason));
                    ui.add_space(10.0);
                }
                if let Some(notice) = &self.notice {
                    notice_card(ui, ui.visuals().error_fg_color, notice);
                    ui.add_space(10.0);
                }
                if self.cjk_ok == Some(false) && self.lang == Lang::Zh {
                    notice_card(ui, ui.visuals().warn_fg_color, t.font_warning);
                    ui.add_space(10.0);
                }

                if self.targets.is_empty() {
                    self.empty_state(ui, dragging);
                } else {
                    self.results(ui);
                }

                // Outline the window while a file is dragged over it.
                if dragging {
                    let rect = ui.max_rect();
                    ui.painter().add(egui::Shape::rect_stroke(
                        rect,
                        egui::CornerRadius::same(10),
                        egui::Stroke::new(2.0, self.theme.accent),
                        egui::StrokeKind::Middle,
                    ));
                }
            });

        if self.scanning {
            ctx.request_repaint();
        }

        self.script_window(&ctx);
    }
}

impl App {
    /// The title bar, with the actions that are always available.
    fn header(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("header")
            .exact_size(54.0)
            .frame(
                egui::Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(egui::Margin::symmetric(20, 12)),
            )
            .show(ui, |ui| {
                let t = Text::of(self.lang);
                ui.horizontal(|ui| {
                    // The window title already names the app, so the bar only
                    // carries the actions.
                    if primary_button(ui, t.pick_folders, self.theme.accent).clicked() {
                        self.pick_folders();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(self.lang.switch_label()).size(12.0),
                                )
                                .min_size(egui::vec2(34.0, 24.0)),
                            )
                            .on_hover_text(format!("{} · {}", t.language, self.lang.name()))
                            .clicked()
                        {
                            self.set_language(self.lang.other());
                        }
                        if ui
                            .add_enabled(!self.targets.is_empty(), egui::Button::new(t.copy_result))
                            .clicked()
                        {
                            if let Some(report) = &self.report {
                                ui.ctx().copy_text(report::to_text(report, t, false));
                            }
                        }
                        let has_script = self
                            .report
                            .as_ref()
                            .is_some_and(|report| killscript::has_targets(report));
                        if ui
                            .add_enabled(has_script, egui::Button::new(t.generate_script))
                            .on_hover_text(t.script_purpose)
                            .clicked()
                        {
                            if let Some(report) = &self.report {
                                let script = killscript::to_script(report, t);
                                ui.ctx().copy_text(script.clone());
                                self.script = Some(script);
                                self.script_open = true;
                                self.script_copied = true;
                            }
                        }
                        if ui
                            .add_enabled(!self.targets.is_empty(), egui::Button::new(t.rescan))
                            .clicked()
                        {
                            let targets = self.targets.clone();
                            self.start_scan(targets);
                        }
                    });
                });
            });
    }

    /// The status bar, with the scan statistics and the rarely used actions.
    fn footer(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("footer")
            .exact_size(32.0)
            .frame(
                egui::Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(egui::Margin::symmetric(20, 7)),
            )
            .show(ui, |ui| {
                let t = Text::of(self.lang);
                let muted = ui.visuals().weak_text_color();
                ui.horizontal(|ui| {
                    let mut stats = Vec::new();
                    if let Some(report) = &self.report {
                        stats.push(t.scanned(report.scanned));
                        if report.denied > 0 {
                            stats.push(t.denied(report.denied));
                        }
                        if report.truncated {
                            stats.push(t.truncated.to_string());
                        }
                    }
                    if !stats.is_empty() {
                        ui.label(egui::RichText::new(stats.join(" · ")).small().color(muted));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !self.elevated
                            && ui
                                .add(egui::Button::new(
                                    egui::RichText::new(t.admin).small().color(muted),
                                ))
                                .clicked()
                        {
                            if let Err(error) = relaunch_as_admin(t) {
                                self.notice = Some(error);
                            }
                        }
                    });
                });
            });
    }

    /// The empty screen, shown until something is dropped in.
    fn empty_state(&mut self, ui: &mut egui::Ui, dragging: bool) {
        let t = Text::of(self.lang);
        ui.vertical_centered(|ui| {
            ui.add_space(56.0);
            ui.add(
                egui::Image::new(egui::load::SizedTexture::from_handle(&self.icon))
                    .fit_to_exact_size(egui::vec2(72.0, 72.0)),
            );
            ui.add_space(20.0);
            ui.label(
                egui::RichText::new(if dragging {
                    t.release_to_check
                } else {
                    t.drag_here
                })
                .size(20.0)
                .strong(),
            );
            ui.add_space(6.0);
            ui.label(egui::RichText::new(t.empty_subtitle).color(ui.visuals().weak_text_color()));
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(t.empty_hint)
                    .small()
                    .color(ui.visuals().weak_text_color()),
            );
        });
    }

    /// The targets that were dropped in, and the findings.
    fn results(&mut self, ui: &mut egui::Ui) {
        let t = Text::of(self.lang);
        // The chips live in their own horizontal scroll area, so that a long
        // list of targets does not push the results out of view.
        egui::ScrollArea::horizontal()
            .id_salt("targets")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(t.targets(self.targets.len()))
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                    for target in &self.targets {
                        let name = target
                            .file_name()
                            .map(|name| name.to_string_lossy().to_string())
                            .unwrap_or_else(|| target.to_string_lossy().to_string());
                        chip(ui, &name).on_hover_text(target.to_string_lossy().to_string());
                    }
                });
            });
        ui.add_space(12.0);

        egui::ScrollArea::vertical()
            .id_salt("results")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.scanning {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(t.scanning);
                    });
                } else if let Some(error) = &self.error {
                    notice_card(ui, ui.visuals().error_fg_color, error);
                } else if let Some(report) = &self.report {
                    show_report(ui, report, t, &self.theme);
                }
            });
    }

    /// Switches the language of the interface.
    fn set_language(&mut self, lang: Lang) {
        self.lang = lang;
        lang.save();
    }

    /// The window with the script that stops the holding processes.
    fn script_window(&mut self, ctx: &egui::Context) {
        let t = Text::of(self.lang);
        let Some(mut script) = self.script.take() else {
            return;
        };
        let mut open = self.script_open;
        let mut copied = false;
        let mut close = false;
        let mut edited = false;
        let was_copied = self.script_copied;
        // The window sits in the middle of the app, so that it does not hide
        // the buttons of the top bar.
        let center = ctx.viewport_rect().center();
        egui::Window::new(t.script_title)
            .id(egui::Id::unique("stop_script_window"))
            .open(&mut open)
            .resizable(true)
            .default_width(580.0)
            .default_pos(center - egui::vec2(290.0, 210.0))
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(t.script_hint)
                        .small()
                        .color(ui.visuals().warn_fg_color),
                );
                ui.label(
                    egui::RichText::new(t.script_save_hint)
                        .small()
                        .color(ui.visuals().weak_text_color()),
                );
                ui.add_space(6.0);
                // The script is shown in a scroll box, so that a long script
                // does not make the window taller than the app.
                egui::ScrollArea::vertical()
                    .id_salt("script_text")
                    .max_height(300.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let response = ui.add(
                            egui::TextEdit::multiline(&mut script)
                                .code_editor()
                                .desired_width(520.0),
                        );
                        edited = response.changed();
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(t.script_copy).clicked() {
                        copied = true;
                    }
                    if ui.button(t.close).clicked() {
                        close = true;
                    }
                });
                if was_copied || copied {
                    ui.label(
                        egui::RichText::new(t.script_copied)
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                }
            });
        if close {
            open = false;
        }
        if copied {
            ctx.copy_text(script.clone());
            self.script_copied = true;
        }
        if edited {
            // The clipboard no longer holds what is on screen.
            self.script_copied = false;
        }
        self.script_open = open;
        self.script = Some(script);
    }

    /// Opens the folder picker and scans whatever was chosen.
    fn pick_folders(&mut self) {
        let title = match self.lang {
            Lang::Zh => "选择要检查的文件夹",
            Lang::En => "Choose the folders to check",
        };
        if let Some(paths) = rfd::FileDialog::new().set_title(title).pick_folders() {
            self.start_scan(paths);
        }
    }
}

/// Takes the paths that were dropped onto the window, if any.
///
/// Dropped paths are delivered for a single frame only, so they are consumed
/// here and never looked at again.
fn take_dropped(ctx: &egui::Context) -> Vec<PathBuf> {
    let dropped: Vec<PathBuf> = ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|file| file.path().to_path_buf())
            .collect()
    });
    if dropped.is_empty() {
        return Vec::new();
    }
    ctx.input_mut(|i| i.raw.dropped_files.clear());
    dropped
}

/// Renders the scan result.
fn show_report(ui: &mut egui::Ui, report: &ScanReport, t: &Text, theme: &Theme) {
    let blocking: Vec<&scan::PathEntry> = report.entries.iter().filter(|e| e.blocking).collect();
    let openers: Vec<&scan::PathEntry> = report.entries.iter().filter(|e| !e.blocking).collect();

    if blocking.is_empty() {
        status_card(
            ui,
            theme.clear,
            t.clear_title,
            &[t.clear_detail.to_string()],
        );
    } else {
        // The processes that block the deletion, and the ones that only have
        // the path open.
        let mut blockers: BTreeMap<u32, String> = BTreeMap::new();
        let mut candidates: BTreeMap<u32, String> = BTreeMap::new();
        for entry in &blocking {
            let target = if entry.exact {
                &mut blockers
            } else {
                &mut candidates
            };
            for holder in &entry.holders {
                target
                    .entry(holder.pid)
                    .or_insert_with(|| holder.name.clone());
            }
        }

        let mut lines = Vec::new();
        if !blockers.is_empty() {
            lines.push(format!(
                "{}{}{}",
                t.blocking_processes,
                t.colon,
                describe_processes(&blockers, t)
            ));
        }
        if !candidates.is_empty() {
            lines.push(format!(
                "{}{}{}",
                t.possible_processes,
                t.colon,
                describe_processes(&candidates, t)
            ));
        }
        status_card(ui, theme.blocked, &t.blocked(blocking.len()), &lines);
    }

    for entry in &blocking {
        ui.add_space(8.0);
        show_entry(ui, entry, t, theme);
    }

    if !openers.is_empty() {
        ui.add_space(14.0);
        ui.label(
            egui::RichText::new(t.openers_header)
                .small()
                .color(ui.visuals().weak_text_color()),
        );
        for entry in &openers {
            ui.add_space(8.0);
            show_entry(ui, entry, t, theme);
        }
    }
}

/// Renders a single path together with the processes holding it.
fn show_entry(ui: &mut egui::Ui, entry: &scan::PathEntry, t: &Text, theme: &Theme) {
    let color = if entry.blocking {
        theme.blocked
    } else {
        theme.opened
    };
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                dot(ui, color, 7.0);
                path_label(
                    ui,
                    &entry.path.to_string_lossy(),
                    ui.visuals().text_color(),
                    12.0,
                );
            });
            if entry.blocking && !entry.exact {
                ui.label(
                    egui::RichText::new(t.openers_hint)
                        .small()
                        .color(ui.visuals().weak_text_color()),
                );
            }
            if entry.holders.is_empty() {
                ui.label(
                    egui::RichText::new(t.no_holder)
                        .small()
                        .color(ui.visuals().weak_text_color()),
                );
            }
            for holder in &entry.holders {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(process_name(&holder.name, t)).strong());
                    ui.label(
                        egui::RichText::new(format!("PID {}", holder.pid))
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                });
                if let Some(image_path) = &holder.image_path {
                    path_label(ui, image_path, ui.visuals().weak_text_color(), 11.0);
                }
            }
        });
}

/// A card with a coloured dot, a headline and a few lines of detail.
fn status_card(ui: &mut egui::Ui, color: egui::Color32, title: &str, lines: &[String]) {
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                dot(ui, color, 8.0);
                ui.label(egui::RichText::new(title).strong().size(15.0));
            });
            if !lines.is_empty() {
                ui.indent("detail", |ui| {
                    for line in lines {
                        ui.label(egui::RichText::new(line).color(ui.visuals().weak_text_color()));
                    }
                });
            }
        });
}

/// A card for warnings and errors.
fn notice_card(ui: &mut egui::Ui, color: egui::Color32, text: &str) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.18))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                dot(ui, color, 7.0);
                ui.label(egui::RichText::new(text).color(color));
            });
        });
}

/// The main call to action.
fn primary_button(ui: &mut egui::Ui, text: &str, accent: egui::Color32) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).color(egui::Color32::WHITE))
            .fill(accent)
            .corner_radius(egui::CornerRadius::same(6))
            .min_size(egui::vec2(0.0, 30.0)),
    )
}

/// A small chip holding a path name.
fn chip(ui: &mut egui::Ui, text: &str) -> egui::Response {
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).monospace().size(11.0));
        })
        .response
}

/// A small coloured dot, marking the status of a path.
fn dot(ui: &mut egui::Ui, color: egui::Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter()
        .add(egui::Shape::circle_filled(rect.center(), size / 2.0, color));
}

/// A label that breaks long paths anywhere, instead of letting them run off.
fn path_label(ui: &mut egui::Ui, text: &str, color: egui::Color32, size: f32) {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        text,
        0.0,
        egui::text::TextFormat::simple(egui::FontId::monospace(size), color),
    );
    job.wrap.break_anywhere = true;
    ui.add(egui::Label::new(egui::WidgetText::LayoutJob(job.into())).wrap());
}

/// Formats a set of processes as "name · PID 123、other.exe · PID 456".
fn describe_processes(processes: &BTreeMap<u32, String>, t: &Text) -> String {
    processes
        .iter()
        .map(|(pid, name)| format!("{} · PID {}", process_name(name, t), pid))
        .collect::<Vec<_>>()
        .join(t.list_separator())
}

/// The display name of a process.
fn process_name<'a>(name: &'a str, t: &Text) -> &'a str {
    if name.is_empty() {
        t.unknown_process
    } else {
        name
    }
}

/// Loads the application icon as a texture, for the empty screen.
fn load_icon(ctx: &egui::Context) -> egui::TextureHandle {
    const SIZE: usize = 256;
    let rgba: Vec<u8> = include_bytes!("../assets/icon.rgba").to_vec();
    let image = egui::ColorImage::from_rgba_unmultiplied([SIZE, SIZE], &rgba);
    ctx.load_texture("app-icon", image, egui::TextureOptions::LINEAR)
}

/// Starts another copy of this program with an elevated token.
fn relaunch_as_admin(t: &Text) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = win::wide(&exe.to_string_lossy());
    let verb = win::wide("runas");
    let result = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            exe.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW returns a value of 32 or less when it fails.
    if (result as isize) <= 32 {
        Err(t.admin_error(result as i32))
    } else {
        Ok(())
    }
}

/// Makes sure Chinese text can be rendered by loading a CJK font from the
/// system, in case the font fallback does not find one.
fn install_cjk_font(ctx: &egui::Context) {
    // The fonts are tried in order of preference. Noto Sans SC is the nicest
    // of them, 微软雅黑 ships with Windows, 黑体 and 宋体 are the last resorts.
    const CANDIDATES: &[&str] = &[
        r"C:\Windows\Fonts\NotoSansSC-VF.ttf",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\Deng.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
    ];
    for path in CANDIDATES {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        ctx.add_font(egui::FontInsert::new(
            "cjk",
            egui::FontData::from_owned(bytes),
            vec![egui::InsertFontFamily {
                family: egui::FontFamily::Proportional,
                priority: egui::FontPriority::Lowest,
            }],
        ));
        return;
    }
}

/// The window icon, matching the icon embedded in the executable.
///
/// The pixels are the raw RGBA buffer that `tools/make_icon.py` writes, so that
/// no image decoder is needed at runtime.
fn app_icon() -> egui::IconData {
    const SIZE: u32 = 256;
    const RGBA: &[u8] = include_bytes!("../assets/icon.rgba");
    debug_assert_eq!(RGBA.len(), (SIZE * SIZE * 4) as usize);
    egui::IconData {
        rgba: RGBA.to_vec(),
        width: SIZE,
        height: SIZE,
    }
}

fn main() -> eframe::Result<()> {
    let action = match cli::parse(std::env::args_os().skip(1).collect()) {
        Ok(action) => action,
        Err(error) => {
            console::attach();
            console::write(console::STDERR, &format!("{error}\n"));
            console::write(console::STDERR, &cli::usage(Text::of(Lang::load())));
            std::process::exit(2);
        }
    };

    match action {
        cli::Action::Help { lang } => {
            console::attach();
            console::write(console::STDOUT, &cli::usage(Text::of(lang)));
            std::process::exit(0);
        }
        cli::Action::Version => {
            console::attach();
            console::write(
                console::STDOUT,
                &format!("{} {}\n", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION")),
            );
            std::process::exit(0);
        }
        cli::Action::Report {
            targets,
            lang,
            quiet,
        } => {
            console::attach();
            std::process::exit(cli::run(&targets, lang, quiet));
        }
        cli::Action::Gui { lang } => run_window(lang),
    }
}

/// Opens the window.
fn run_window(lang: Option<Lang>) -> eframe::Result<()> {
    let lang = lang.unwrap_or_else(Lang::load);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(Text::of(lang).window_title)
            .with_inner_size([760.0, 620.0])
            .with_min_inner_size([560.0, 420.0])
            .with_icon(app_icon())
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        Text::of(lang).window_title,
        options,
        Box::new(move |cc| {
            install_cjk_font(&cc.egui_ctx);
            Ok(Box::new(App::new(&cc.egui_ctx, lang)) as Box<dyn eframe::App>)
        }),
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use eframe::egui;

    #[derive(Debug)]
    struct TestFile(PathBuf);

    impl egui::DroppedFile for TestFile {
        fn path(&self) -> &std::path::Path {
            &self.0
        }

        fn bytes(&self) -> Result<Vec<u8>, String> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn dropped_paths_are_picked_up_exactly_once() {
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        input
            .dropped_files
            .push(Arc::new(TestFile(PathBuf::from(r"C:\one"))));
        input
            .dropped_files
            .push(Arc::new(TestFile(PathBuf::from(r"C:\two"))));

        let mut first = Vec::new();
        let mut output = ctx.run_ui(input, |ctx| {
            first = super::take_dropped(ctx);
        });
        output.textures_delta.clear();
        assert_eq!(
            first,
            vec![PathBuf::from(r"C:\one"), PathBuf::from(r"C:\two")],
            "every dropped path should be picked up"
        );

        // The next frame must not see the same drop again.
        let mut second = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ctx| {
            second = super::take_dropped(ctx);
        });
        output.textures_delta.clear();
        assert!(second.is_empty(), "the drop should not be reported twice");
    }
}
