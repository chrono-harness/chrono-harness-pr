use chrono_host_release::verified_recipe::template_build;

fn main() {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    let bash3 = args.pop().is_some_and(|major| major == "3");
    let status =
        template_build::host::run_script_for_bash(&args, bash3).unwrap_or_else(|message| {
            eprintln!("{message}");
            2
        });
    std::process::exit(status);
}
