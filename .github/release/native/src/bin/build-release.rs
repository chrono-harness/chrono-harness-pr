#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use chrono_host_release::verified_recipe::template_build;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

/// The script appends the Bash major version. The builder owns validation
/// of the remaining arguments, including the diagnostic for malformed input.
#[cfg_attr(verus_keep_ghost, verus_spec(reply =>
    requires
        forall|a: &'a T| bytes.requires((a,)),
        forall|prefix: &'a [T], old: bool| run.requires((prefix, old)),
    ensures if args.len() == 0 {
        run.ensures((args, false), reply)
    } else {
        exists|prefix: &'a [T], major: &'a [u8], old: bool|
            prefix@ == args@.take(args.len() - 1)
            && old == (major@.len() == 1 && major@[0] == 51u8)
            && #[trigger] bytes.ensures((&args[args.len() - 1],), major)
            && #[trigger] run.ensures((prefix, old), reply)
    },
))]
pub(crate) fn build<'a, T: 'a, E>(
    args: &'a [T],
    bytes: impl FnOnce(&'a T) -> &'a [u8],
    run: impl FnOnce(&'a [T], bool) -> Result<i32, E>,
) -> Result<i32, E> {
    if args.is_empty() {
        return run(args, false);
    }
    let last = args.len() - 1;
    let (prefix, _) = args.split_at(last);
    let major = bytes(&args[last]);
    run(prefix, major.len() == 1 && major[0] == b'3')
}

#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    ensures out == match reply {
        Ok(code) => (code, None),
        Err(message) => (2i32, Some(message)),
    },
))]
pub(crate) fn outcome<E>(reply: Result<i32, E>) -> (i32, Option<E>) {
    match reply {
        Ok(code) => (code, None),
        Err(message) => (2, Some(message)),
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary fbb7c17522b8547c594014be9752cdb231c45072ba461134c4262edf02b463e2 Project OS arguments to build and emit the diagnostic and exit status from outcome.
pub(crate) fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let (status, diagnostic) = outcome(build(
        &args,
        |arg| arg.as_encoded_bytes(),
        template_build::host::run_script_for_bash,
    ));
    if let Some(message) = diagnostic {
        eprintln!("{message}");
    }
    std::process::exit(status);
}
