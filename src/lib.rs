//! The parts of the program that do not need a window.
//!
//! The window itself lives in `main.rs`, the console tool in
//! `src/bin/folder-lock-finder-cli.rs`. Both share this library.

pub mod cli;
pub mod console;
pub mod i18n;
pub mod killscript;
pub mod procs;
pub mod report;
pub mod scan;
pub mod theme;
pub mod win;
