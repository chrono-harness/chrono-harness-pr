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
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 41ad46428748f80dfb0c90748eb8d2e2fc59c4a5f75837d19b3fdaabc980c77f Decode process arguments and pass supported modes to the development runner.
fn main() -> ExitCode {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [kind, entry, major, rest @ ..] if supported(kind == "native", kind == "public") => {
            ExitCode::from(chrono_pr::development_command::run(
                kind, entry, major, rest,
            ))
        }
        _ => ExitCode::from(2),
    }
}
