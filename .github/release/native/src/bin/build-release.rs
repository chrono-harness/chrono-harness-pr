#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use chrono_host_release::verified_recipe::template_build;

#[cfg(not(verus_keep_ghost))]
// verus-boundary 4670da1201c0ece6b59438c3b28457fdbfd2d0b9dadbcea0ac86d1c409f2d819 Decode OS arguments and return the host release builder's process status.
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
