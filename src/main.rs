use emojipick::{cli, headless, paths, single_instance, ui};

fn main() -> std::process::ExitCode {
    let command = match cli::parse(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(err) => {
            eprintln!("emojipick: {err}");
            return std::process::ExitCode::FAILURE;
        }
    };

    match command {
        cli::Command::Version => {
            println!("emojipick 0.1.0");
            std::process::ExitCode::SUCCESS
        }
        cli::Command::Help => {
            println!(
                "usage: emojipick <grid|quick> | --search <query> [--limit N] | --version"
            );
            std::process::ExitCode::SUCCESS
        }
        cli::Command::Search { query, limit } => {
            for line in headless::search_lines(&query, limit) {
                println!("{line}");
            }
            std::process::ExitCode::SUCCESS
        }
        cli::Command::Grid => run_gui(ui::Mode::Grid),
        cli::Command::Quick => run_gui(ui::Mode::Quick),
    }
}

fn run_gui(mode: ui::Mode) -> std::process::ExitCode {
    let _lock = match single_instance::try_acquire(&paths::lock_path()) {
        Some(lock) => lock,
        None => return std::process::ExitCode::SUCCESS,
    };
    ui::run(mode)
}
