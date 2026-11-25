fn main() -> std::process::ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("emojipick 0.1.0");
        return std::process::ExitCode::SUCCESS;
    }
    eprintln!("emojipick: not implemented");
    std::process::ExitCode::FAILURE
}
