#![allow(unexpected_cfgs)]

mod contract_replay;
#[cfg(not(verus_keep_ghost))]
use std::fs;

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

// Keep the caller's stdin and PATH private to this process. Only the time
// between observations is virtual. Each command still replays a tape entry.
#[cfg(not(verus_keep_ghost))]
fn watch_with_virtual_time() -> ! {
    use std::io::Write;
    let completed_calls = || {
        fs::read_to_string("index")
            .unwrap()
            .parse::<usize>()
            .unwrap()
    };
    let mut waits = Vec::new();
    let result = chrono_pr::run_with_wait(
        &std::env::args_os().skip(2).collect::<Vec<_>>(),
        |number| {
            fs::write("published-after", completed_calls().to_string())?;
            writeln!(std::io::stdout(), "{number}")
        },
        |delay| waits.push((completed_calls(), delay)),
    );
    fs::write("waits.json", serde_json::to_vec(&waits).unwrap()).unwrap();
    print!("{}", result.stdout);
    eprint!("{}", result.stderr);
    std::process::exit(result.exit_code.into());
}

#[cfg(not(verus_keep_ghost))]
pub(crate) fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.first().is_some_and(|arg| arg == "test-watch") {
        watch_with_virtual_time();
    }
    // Simulate an independently installed product returning the wrong status.
    if args.first().is_some_and(|arg| arg == "contribution-queue") {
        // The single-request fixture also reports a corrupt call. Give the
        // verifier matching counts so its readback reaches the bad record.
        if args.ends_with(&["--pr".to_owned(), "7".to_owned()]) {
            fs::write("calls.jsonl", b"{\"args\":[],\"stdin\":\"unexpected\"}\n").unwrap();
            fs::write("delivered.jsonl", b"{\"index\":0,\"exit\":0}\n").unwrap();
        }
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
    if step["echo_token"] == true {
        assert_eq!(step["credential"], "app");
        // replay has already checked that this is the synthetic fixture value.
        let token = std::env::var("GH_TOKEN").unwrap();
        println!("{token}");
        eprintln!("{token}");
    }
    #[cfg(target_os = "linux")]
    if let Some(reap_delay) = step["reap_delay_ms"].as_u64() {
        use std::{
            io::Read,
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
