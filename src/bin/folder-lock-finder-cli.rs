//! The command line version of the tool.
//!
//! This is a console application, so a script can wait for it and read its
//! exit code. The windowed program cannot do that: `cmd.exe` does not wait for
//! a program without a console.

use folder_lock_finder::cli;
use folder_lock_finder::console;
use folder_lock_finder::i18n::{Lang, Text};

fn main() {
    let action = match cli::parse(std::env::args_os().skip(1).collect()) {
        Ok(action) => action,
        Err(error) => {
            console::write(console::STDERR, &format!("{error}\n"));
            console::write(console::STDERR, &cli::usage(&Text::of(Lang::load())));
            std::process::exit(2);
        }
    };

    match action {
        cli::Action::Help { lang } => {
            console::write(console::STDOUT, &cli::usage(&Text::of(lang)));
            std::process::exit(0);
        }
        cli::Action::Version => {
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
            std::process::exit(cli::run(&targets, lang, quiet));
        }
        cli::Action::Gui { .. } => {
            // A console program has no window to open.
            console::write(console::STDOUT, &cli::usage(&Text::of(Lang::load())));
            std::process::exit(2);
        }
    }
}
