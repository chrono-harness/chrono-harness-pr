use std::process::ExitCode;

fn main() -> ExitCode {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [kind, entry, major, rest @ ..] if kind == "native" || kind == "public" => ExitCode::from(
            chrono_pr::development_command::run(kind, entry, major, rest),
        ),
        _ => ExitCode::from(2),
    }
}
