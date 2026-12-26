fn main() -> std::process::ExitCode {
    platini_core::cli_main(&std::env::args().skip(1).collect::<Vec<_>>())
}
