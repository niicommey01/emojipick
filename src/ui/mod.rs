#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Quick,
    Grid,
}

pub fn run(_mode: Mode) -> std::process::ExitCode {
    eprintln!("emojipick: ui not implemented");
    std::process::ExitCode::FAILURE
}
