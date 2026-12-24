#[cfg(not(verus_keep_ghost))]
use std::process::ExitCode;
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;
verus! {
pub fn supported(kind_is_native: bool, kind_is_public: bool) -> (ok: bool)
    ensures ok == (kind_is_native || kind_is_public),
{ kind_is_native || kind_is_public }

/// Keep the three launcher fields separate from the script's own arguments.
pub(crate) fn dispatch<'a, T: 'a, F>(
    args: &'a [T], native: bool, public: bool, run: F,
) -> (code: u8)
    where F: FnOnce(&'a T, &'a T, &'a T, &'a [T]) -> u8,
    requires forall|k: &'a T, e: &'a T, m: &'a T, rest: &'a [T]| run.requires((k, e, m, rest)),
    ensures if args.len() < 3 || !(native || public) {
        code == 2
    } else {
        exists|rest: &'a [T]| rest@ == args@.skip(3)
            && #[trigger] run.ensures((&args[0], &args[1], &args[2], rest), code)
    },
{
    if args.len() < 3 || !supported(native, public) {
        return 2;
    }
    let (_, rest) = args.split_at(3);
    run(&args[0], &args[1], &args[2], rest)
}
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 2c03c6f11e2ea2be8e69bcef150ccc7530ddde6be08536a087850a6bb6740624 Read OS arguments, project the first token for dispatch and return the runner status.
fn main() -> ExitCode {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let kind = args.first();
    ExitCode::from(dispatch(
        &args,
        kind.is_some_and(|k| k == "native"),
        kind.is_some_and(|k| k == "public"),
        |kind, entry, major, rest| chrono_pr::development_command::run(kind, entry, major, rest),
    ))
}
