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
// verus-boundary ca15fa5e7489f700baa9edcec4f789eddb19c89b99135d3aa380d4c613826ce7 Apply initial and published to filesystem metadata and link results.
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
    let result = (|| {
        if interrupted() {
            return Err(1);
        }
        fs::write(&tmp, DEFAULT).map_err(|e| {
            eprintln!("{}: {e}", tmp.display());
            1u8
        })?;
        if interrupted() {
            return Err(1);
        }
        let linked = publish(&tmp, policy);
        // Match the original post-race -f check, distinct from initial link rejection.
        if !published(linked, !linked && policy.is_file(), interrupted()) {
            if !interrupted() {
                eprintln!("cannot install {}", policy.display());
            }
            return Err(1);
        }
        Ok(())
    })();
    if let Err(e) = fs::remove_file(&tmp) {
        if e.kind() != std::io::ErrorKind::NotFound {
            eprintln!("{}: {e}", tmp.display());
        }
    }
    result
}

#[cfg(not(verus_keep_ghost))]
#[allow(dead_code)]
// verus-boundary d513d0a7fca3abe689f0a32f9f6390b1104fc65dbd60b360a17c734edf774013 Install signal handlers and invoke filesystem staging helpers.
fn main() -> std::process::ExitCode {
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
                .map_err(|e| {
                    eprintln!("mktemp: {e}");
                    if e.kind() == std::io::ErrorKind::NotFound {
                        127u8
                    } else {
                        126u8
                    }
                })?;
            if !out.status.success() {
                return Err(out.status.code().unwrap_or(1) as u8);
            }
            let mut name = out.stdout;
            while name.last() == Some(&b'\n') {
                name.pop();
            }
            Ok(PathBuf::from(OsString::from_vec(name)))
        },
        |tmp, path| {
            Command::new("ln")
                .arg(tmp)
                .arg(path)
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        },
        || STOP.load(Ordering::Relaxed),
    );
    ExitCode::from(result.err().unwrap_or(0))
}
