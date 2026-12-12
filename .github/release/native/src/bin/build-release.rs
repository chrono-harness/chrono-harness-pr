use chrono_host_release::verified_recipe::template_build;

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let status = template_build::host::run_script(&args).unwrap_or_else(|message| {
        eprintln!("{message}");
        2
    });
    std::process::exit(status);
}
