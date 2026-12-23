//! The program `invproj`: `proj` in the other direction. It looks at its own name.

fn main() -> std::process::ExitCode {
    projrs_cli::run(projrs_cli::proj::main)
}
