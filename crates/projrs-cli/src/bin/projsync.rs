//! The program `projsync`.

fn main() -> std::process::ExitCode {
    projrs_cli::run(projrs_cli::projsync::main)
}
