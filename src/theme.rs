//! Optional user colours, read from `theme.json` next to the executable.

use std::os::windows::fs::MetadataExt;

use eframe::egui::Color32;
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

/// Largest `theme.json` that will be read.
const MAX_THEME_BYTES: u64 = 64 * 1024;

/// The colours used across the interface.
pub struct Theme {
    /// Brand colour, matching the application icon.
    pub accent: Color32,
    /// A path that cannot be deleted.
    pub blocked: Color32,
    /// A path that is open but does not block deletion.
    pub opened: Color32,
    /// Nothing is in the way.
    pub clear: Color32,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            accent: Color32::from_rgb(96, 132, 246),
            blocked: Color32::from_rgb(238, 116, 106),
            opened: Color32::from_rgb(133, 143, 166),
            clear: Color32::from_rgb(94, 190, 142),
        }
    }
}

/// Why a `theme.json` could not be applied.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeError {
    /// Larger than `MAX_THEME_BYTES`.
    TooLarge,
    /// Not a regular file (for example, a directory).
    NotRegularFile,
    /// A symlink or other reparse point.
    Symlink,
    /// The file could not be read.
    ReadError,
    /// Not a flat JSON object of string values.
    BadJson,
    /// A known colour key has a value other than `#rrggbb`.
    BadColor(&'static str),
}

/// Loads the theme from `theme.json` beside the executable.
///
/// Only that one path is ever considered: the working directory and the folders
/// being scanned are ignored. A missing file is normal and produces no error.
/// Returns the colours to use (falling back per key) and an optional reason to
/// show the user.
pub fn load() -> (Theme, Option<ThemeError>) {
    let Some(path) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("theme.json")))
    else {
        return (Theme::default(), None);
    };

    // Check before reading, because std::fs::read follows symlinks.
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return (Theme::default(), None);
        }
        Err(_) => return (Theme::default(), Some(ThemeError::ReadError)),
    };
    if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return (Theme::default(), Some(ThemeError::Symlink));
    }
    if !meta.is_file() {
        return (Theme::default(), Some(ThemeError::NotRegularFile));
    }
    if meta.len() > MAX_THEME_BYTES {
        return (Theme::default(), Some(ThemeError::TooLarge));
    }

    let Ok(bytes) = std::fs::read(&path) else {
        return (Theme::default(), Some(ThemeError::ReadError));
    };
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return (Theme::default(), Some(ThemeError::BadJson));
    };
    parse(text)
}

/// Parses the text of a `theme.json`, e.g. `{"accent": "#ff0000"}`.
///
/// Unknown keys are ignored; recognised keys with a bad value leave that colour
/// at its default so the other overrides still take effect.
pub fn parse(input: &str) -> (Theme, Option<ThemeError>) {
    let mut theme = Theme::default();
    let entries = match flat_json(input) {
        Ok(entries) => entries,
        Err(()) => return (theme, Some(ThemeError::BadJson)),
    };
    let mut error = None;
    for (key, value) in entries {
        let (name, slot) = match key.as_str() {
            "accent" => ("accent", &mut theme.accent),
            "blocked" => ("blocked", &mut theme.blocked),
            "opened" => ("opened", &mut theme.opened),
            "clear" => ("clear", &mut theme.clear),
            _ => continue,
        };
        match parse_rgb(&value) {
            Some(color) => *slot = color,
            None if error.is_none() => error = Some(ThemeError::BadColor(name)),
            None => {}
        }
    }
    (theme, error)
}

/// Parses a flat JSON object whose keys and values are both strings.
/// Rejects trailing commas, unescaped control characters and nested values.
fn flat_json(input: &str) -> Result<Vec<(String, String)>, ()> {
    let mut p = Parser { s: input, pos: 0 };
    p.ws();
    if !p.eat('{') {
        return Err(());
    }
    let mut entries = Vec::new();
    p.ws();
    if p.eat('}') {
        return if p.pos == input.len() {
            Ok(entries)
        } else {
            Err(())
        };
    }
    loop {
        p.ws();
        let key = p.string()?;
        p.ws();
        if !p.eat(':') {
            return Err(());
        }
        p.ws();
        let value = p.string()?;
        entries.push((key, value));
        p.ws();
        if p.eat(',') {
            continue;
        }
        if p.eat('}') {
            p.ws();
            return if p.pos == input.len() {
                Ok(entries)
            } else {
                Err(())
            };
        }
        return Err(());
    }
}

struct Parser<'a> {
    s: &'a str,
    pos: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.s[self.pos..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_whitespace())
        {
            self.pos += 1;
        }
    }

    fn eat(&mut self, expected: char) -> bool {
        if self.s[self.pos..].starts_with(expected) {
            self.pos += expected.len_utf8();
            true
        } else {
            false
        }
    }

    fn string(&mut self) -> Result<String, ()> {
        if !self.eat('"') {
            return Err(());
        }
        let mut out = String::new();
        loop {
            let c = self.s[self.pos..].chars().next().ok_or(())?;
            self.pos += c.len_utf8();
            match c {
                '"' => return Ok(out),
                '\\' => {
                    let esc = self.s[self.pos..].chars().next().ok_or(())?;
                    self.pos += esc.len_utf8();
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{0008}'),
                        'f' => out.push('\u{000C}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        // Unicode escapes are not needed for colour keys or hex
                        // values; rejecting them keeps the parser small.
                        _ => return Err(()),
                    }
                }
                c if (c as u32) < 0x20 => return Err(()),
                c => out.push(c),
            }
        }
    }
}

fn parse_rgb(value: &str) -> Option<Color32> {
    let hex = value.strip_prefix('#')?.as_bytes();
    if hex.len() != 6 {
        return None;
    }
    let mut rgb = [0u8; 3];
    for (i, pair) in hex.as_chunks::<2>().0.iter().enumerate() {
        rgb[i] = nibble(pair[0])? << 4 | nibble(pair[1])?;
    }
    Some(Color32::from_rgb(rgb[0], rgb[1], rgb[2]))
}

fn nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{parse, Theme, ThemeError};
    use eframe::egui::Color32;

    #[test]
    fn missing_keys_keep_defaults() {
        let (theme, error) = parse(r##"{"accent": "#ff0000"}"##);
        assert_eq!(error, None);
        assert_eq!(theme.accent, Color32::from_rgb(255, 0, 0));
        assert_eq!(theme.blocked, Theme::default().blocked);
    }

    #[test]
    fn windows_line_endings_are_allowed() {
        let (theme, error) = parse("{\"accent\": \"#ff0000\"}\r\n");
        assert_eq!(error, None);
        assert_eq!(theme.accent, Color32::from_rgb(255, 0, 0));
    }

    #[test]
    fn all_four_colors_and_unknown_keys() {
        let (theme, error) = parse(
            r##"{
                "accent": "#010203",
                "blocked": "#AABBCC",
                "opened": "#112233",
                "clear": "#00ff00",
                "extra": "a \"quoted\" value"
            }"##,
        );
        assert_eq!(error, None);
        assert_eq!(theme.accent, Color32::from_rgb(1, 2, 3));
        assert_eq!(theme.blocked, Color32::from_rgb(0xaa, 0xbb, 0xcc));
        assert_eq!(theme.opened, Color32::from_rgb(0x11, 0x22, 0x33));
        assert_eq!(theme.clear, Color32::from_rgb(0, 255, 0));
    }

    #[test]
    fn bad_color_only_resets_that_key() {
        let (theme, error) = parse(r##"{"accent": "red", "blocked": "#123456"}"##);
        assert_eq!(error, Some(ThemeError::BadColor("accent")));
        assert_eq!(theme.accent, Theme::default().accent);
        assert_eq!(theme.blocked, Color32::from_rgb(0x12, 0x34, 0x56));
    }

    #[test]
    fn malformed_json_falls_back_to_all_defaults() {
        for bad in [
            "",
            "{} trailing",
            r##"{"accent": "#ff0000",}"##,
            r##"{"accent": 123}"##,
            r##"{"accent": {"nested": "#ff0000"}}"##,
            "{\"accent\": \"#ff0000\n\"}",
        ] {
            let (theme, error) = parse(bad);
            assert_eq!(error, Some(ThemeError::BadJson), "input: {bad}");
            assert_eq!(theme.accent, Theme::default().accent, "input: {bad}");
        }
    }
}
