//! Install the initial host policy exactly once, without replacing later edits.
#![allow(unexpected_cfgs)]
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

enum Action {
    Preserve,
    Reject,
    Stage,
}

#[cfg_attr(verus_keep_ghost, verus_spec(a => ensures
    (a == Action::Stage) == (!exists && !link),
    (a == Action::Preserve) == (exists && regular && !link),
    (a == Action::Reject) == (link || (exists && !regular)),
))]
fn initial(exists: bool, link: bool, regular: bool) -> Action {
    if link || (exists && !regular) {
        Action::Reject
    } else if exists {
        Action::Preserve
    } else {
        Action::Stage
    }
}

#[cfg_attr(verus_keep_ghost, verus_spec(ok => ensures
    ok == (!interrupted && (linked || regular)),
))]
fn published(linked: bool, regular: bool, interrupted: bool) -> bool {
    !interrupted && (linked || regular)
}

/// A successful write includes the next stop observation. Publication observes
/// the link, any regular race winner, then the stop flag, in that order.
/// Only a rejected publication rechecks the flag for the diagnostic.
#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    requires write.requires(()), publish.requires(()), stopped.requires(()),
    ensures if before { out == (Err::<(),u8>(1), false) }
        else { exists|w:Option<bool>| #[trigger] write.ensures((), w)
            && if w != Some(false) { out == (Err::<(),u8>(1), false) }
            else { exists|p:(bool,bool,bool)| #[trigger] publish.ensures((), p)
                && if !p.2 && (p.0 || p.1) { out == (Ok::<(),u8>(()), false) }
                else { out.0 == Err::<(),u8>(1) && stopped.ensures((), !out.1) }
            }
        },
))]
pub(crate) fn staged<W, P, S>(
    before: bool,
    write: W,
    publish: P,
    stopped: S,
) -> (Result<(), u8>, bool)
where
    W: FnOnce() -> Option<bool>,
    P: FnOnce() -> (bool, bool, bool),
    S: FnOnce() -> bool,
{
    if before {
        return (Err(1), false);
    }
    if !matches!(write(), Some(false)) {
        return (Err(1), false);
    }
    let (linked, regular, interrupted) = publish();
    if published(linked, regular, interrupted) {
        (Ok(()), false)
    } else {
        (Err(1), !stopped())
    }
}

/// Cleanup never changes the installation status. Only a missing stage is silent on error.
#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    ensures out.0 == result,
        out.1 == match cleanup {
            Err((false, e)) => Some(e),
            _ => None,
        },
))]
pub(crate) fn finish<E>(
    result: Result<(), u8>,
    cleanup: Result<(), (bool, E)>,
) -> (Result<(), u8>, Option<E>) {
    let diagnostic = match cleanup {
        Err((missing, e)) if !missing => Some(e),
        _ => None,
    };
    (result, diagnostic)
}

#[cfg(not(verus_keep_ghost))]
use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(not(verus_keep_ghost))]
const DEFAULT: &[u8] = br#"{
  "schema": "chrono-output-retention/v2",
  "max_lifetime_seconds": 86400,
  "producers": {
    "lifecycle-original": [
      ".chrono-harness/state/worktrees/",
      ".chrono-harness/state/automatic-cleanup-v2/"
    ],
    "lifecycle-state-original": [
      ".chrono-harness/state/automatic-cleanup-v2/"
    ],
    "check-original": [
      ".chrono-harness/state/"
    ]
  },
  "keep_seconds": 86400,
  "diagnostic_keep_seconds": 86400,
  "max_related_outputs": 512,
  "max_summaries": 128,
  "max_nodes_per_round": 256,
  "max_bytes_per_round": 67108864,
  "max_millis_per_round": 25,
  "max_output_bytes": 1073741824,
  "metadata_keep_seconds": 86400,
  "max_manifest_nodes": 16384,
  "max_metadata_bytes_per_round": 67108864
}
"#;

#[cfg(not(verus_keep_ghost))]
// verus-boundary 5b4e55741f14975457386ce00da8b9c8b4217b4c5fa7295f7462c4965a78a6d9 Observe filesystem and interruption results for initial, staged and finish.
pub fn setup(
    policy: &Path,
    stage: impl FnOnce(&Path) -> Result<PathBuf, u8>,
    publish: impl FnOnce(&Path, &Path) -> bool,
    interrupted: impl Fn() -> bool,
) -> Result<(), u8> {
    let file = policy.symlink_metadata().ok();
    match initial(
        file.is_some(),
        file.as_ref().is_some_and(|m| m.is_symlink()),
        file.as_ref().is_some_and(|m| m.is_file()),
    ) {
        Action::Preserve => return Ok(()),
        Action::Reject => {
            eprintln!("expected a regular host policy at {}", policy.display());
            return Err(1);
        }
        Action::Stage => {}
    }
    let tmp = stage(policy.parent().unwrap())?;
    let (result, report) = staged(
        interrupted(),
        || match fs::write(&tmp, DEFAULT) {
            Ok(()) => Some(interrupted()),
            Err(e) => {
                eprintln!("{}: {e}", tmp.display());
                None
            }
        },
        || {
            let linked = publish(&tmp, policy);
            // Match the original post-race -f check, distinct from initial link rejection.
            (linked, !linked && policy.is_file(), interrupted())
        },
        &interrupted,
    );
    if report {
        eprintln!("cannot install {}", policy.display());
    }
    let cleanup = fs::remove_file(&tmp).map_err(|e| (e.kind() == std::io::ErrorKind::NotFound, e));
    let (result, diagnostic) = finish(result, cleanup);
    if let Some(e) = diagnostic {
        eprintln!("{}: {e}", tmp.display());
    }
    result
}

/// Process creation distinguishes a missing program from a failed exec.
/// A child terminated by a signal has no exit code.
#[cfg_attr(verus_keep_ghost, verus_spec(result => ensures result == match observed {
    Err(true) => Err(127i32),
    Err(false) => Err(126i32),
    Ok((None, _)) => Err(1i32),
    Ok((Some(code), bytes)) => if code == 0 { Ok(bytes) } else { Err(code) },
}))]
pub(crate) fn stage_output<T>(observed: Result<(Option<i32>, T), bool>) -> Result<T, i32> {
    match observed {
        Err(missing) => Err(if missing { 127 } else { 126 }),
        Ok((Some(0), bytes)) => Ok(bytes),
        Ok((Some(code), _)) => Err(code),
        Ok((None, _)) => Err(1),
    }
}

#[cfg_attr(verus_keep_ghost, verus_spec(ok => ensures ok == (code == Some(0i32))))]
pub(crate) fn link_success(code: Option<i32>) -> bool {
    matches!(code, Some(0))
}

/// Command substitution removes trailing line feeds only, even on non-UTF-8 paths.
#[cfg_attr(verus_keep_ghost, verus_spec(n => ensures n <= bytes.len(),
    n > 0 ==> bytes@[n - 1] != 10,
    forall|j:int| n <= j < bytes.len() ==> #[trigger] bytes@[j] == 10,
))]
pub(crate) fn path_len(bytes: &[u8]) -> usize {
    let mut n = bytes.len();
    #[cfg_attr(verus_keep_ghost, verus_spec(invariant n <= bytes.len(),
        forall|j:int| n <= j < bytes.len() ==> #[trigger] bytes@[j] == 10,
        decreases n
    ))]
    while n > 0 && bytes[n - 1] == b'\n' {
        n -= 1;
    }
    n
}

#[cfg_attr(verus_keep_ghost, verus_spec(code => ensures
    code == match result { Ok(()) => 0u8, Err(e) => e },
))]
pub(crate) fn setup_exit(result: Result<(), u8>) -> u8 {
    match result {
        Ok(()) => 0,
        Err(e) => e,
    }
}

#[cfg(not(verus_keep_ghost))]
#[allow(dead_code)]
// verus-boundary e46e71c97c5b16660f306c5d7e2c2b9ee374a3a1d53368f1e457f9127756f03f Install handlers and pass process results to stage_output, path_len, link_success and setup_exit.
pub(crate) fn main() -> std::process::ExitCode {
    use std::{
        ffi::OsString,
        os::unix::ffi::OsStringExt,
        process::{Command, ExitCode, Stdio},
        sync::atomic::{AtomicBool, Ordering},
    };
    static STOP: AtomicBool = AtomicBool::new(false);
    // verus-boundary d345224a7a2dbecd1966f33a6781c3082c122bcc7433f1f96b11ff0797346ddb Store the Unix interruption signal in the process atomic.
    extern "C" fn stop(_: i32) {
        STOP.store(true, Ordering::Relaxed);
    }
    unsafe extern "C" {
        fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    }
    // HUP, INT and TERM on both supported Unix hosts. Only the main thread does cleanup.
    for sig in [1, 2, 15] {
        // SAFETY: stop is a static C function and only stores to a lock-free atomic.
        unsafe {
            signal(sig, stop);
        }
    }
    let result = setup(
        Path::new(".chrono-harness/retention.json"),
        |parent| {
            let out = Command::new("mktemp")
                .arg(parent.join(".check-retention.XXXXXXXX"))
                .stderr(Stdio::inherit())
                .output()
                .map(|out| (out.status.code(), out.stdout))
                .map_err(|e| {
                    eprintln!("mktemp: {e}");
                    e.kind() == std::io::ErrorKind::NotFound
                });
            let mut name = stage_output(out).map_err(|code| code as u8)?;
            name.truncate(path_len(&name));
            Ok(PathBuf::from(OsString::from_vec(name)))
        },
        |tmp, path| {
            let status = Command::new("ln")
                .arg(tmp)
                .arg(path)
                .stderr(Stdio::null())
                .status();
            link_success(status.ok().and_then(|s| s.code()))
        },
        || STOP.load(Ordering::Relaxed),
    );
    ExitCode::from(setup_exit(result))
}
