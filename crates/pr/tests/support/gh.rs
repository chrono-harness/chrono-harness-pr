#![allow(unexpected_cfgs)]

#[path = "../../src/contract_replay.rs"]
mod contract_replay;
#[cfg(not(verus_keep_ghost))]
use std::{fs, io::Read};

// Keep the quiet worker in the mock gh group while its parent, outside the
// group, deliberately postpones reaping. The parent acknowledges registration
// before the original launcher exits so the group never disappears in between.
#[cfg(all(target_os = "linux", not(verus_keep_ghost)))]
fn delayed_reaper(args: &[String]) {
    use std::{
        io::Write,
        os::unix::process::CommandExt,
        process::{Command, Stdio},
    };
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["late-marker", &args[1]])
        .process_group(args[3].parse().unwrap())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    std::io::stdout().write_all(b"R").unwrap();
    std::io::stdout().flush().unwrap();
    let mut status: libc::siginfo_t = unsafe { std::mem::zeroed() };
    assert_eq!(
        unsafe {
            libc::waitid(
                libc::P_PID,
                child.id(),
                &mut status,
                libc::WEXITED | libc::WNOWAIT,
            )
        },
        0
    );
    std::thread::sleep(std::time::Duration::from_millis(args[2].parse().unwrap()));
    assert!(child.wait().unwrap().success());
}

#[cfg(not(verus_keep_ghost))]
pub(crate) fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    // Simulate an independently installed product returning the wrong status.
    if args.first().is_some_and(|arg| arg == "contribution-queue") {
        std::process::exit(17);
    }
    #[cfg(target_os = "linux")]
    if args.first().map(String::as_str) == Some("delayed-reaper") {
        delayed_reaper(&args);
        return;
    }
    if args.first().map(String::as_str) == Some("late-marker") {
        std::thread::sleep(std::time::Duration::from_millis(args[1].parse().unwrap()));
        fs::write("child-finished", b"done").unwrap();
        return;
    }
    let step = contract_replay::replay(&args);
    #[cfg(target_os = "linux")]
    if let Some(reap_delay) = step["reap_delay_ms"].as_u64() {
        use std::{
            os::unix::process::CommandExt,
            process::{Command, Stdio},
        };
        let delay = step["quiet_descendant_ms"].as_u64().unwrap();
        let group = unsafe { libc::getpgrp() };
        let mut helper = Command::new(std::env::current_exe().unwrap())
            .args([
                "delayed-reaper",
                &delay.to_string(),
                &reap_delay.to_string(),
                &group.to_string(),
            ])
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut ready = [0; 1];
        helper
            .stdout
            .take()
            .unwrap()
            .read_exact(&mut ready)
            .unwrap();
        assert_eq!(ready, *b"R");
        return;
    }
    if let Some(delay) = step["quiet_descendant_ms"].as_u64() {
        use std::process::{Command, Stdio};
        let _child = Command::new(std::env::current_exe().unwrap())
            .arg("late-marker")
            .arg(delay.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
    }
    if let Some(ms) = step["sleep_ms"].as_u64() {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
    if step["signal"] == "TERM" {
        unsafe { libc::raise(libc::SIGTERM) };
        panic!("test signal did not terminate gh");
    }
    std::process::exit(step["exit"].as_i64().unwrap_or(0) as i32);
}
