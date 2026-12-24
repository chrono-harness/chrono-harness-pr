#[path = "gh_process/group.rs"]
pub(crate) mod group;

#[cfg(not(verus_keep_ghost))]
use std::collections::BTreeMap;
#[cfg(not(verus_keep_ghost))]
use std::io::{self, Write};
#[cfg(not(verus_keep_ghost))]
use std::path::Path;
#[cfg(not(verus_keep_ghost))]
use std::time::{Duration, Instant};

#[cfg(not(verus_keep_ghost))]
use subprocess::{Exec, ExecExt, JobExt, Redirection};

#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
/// Append the portion accepted by Write. A full stream still accepts an empty write.
pub fn append_output(buffer: &mut Vec<u8>, input: &[u8], limit: usize) -> (written: Option<usize>)
    ensures
        written.is_some() == (old(buffer).len() <= limit
            && (input.len() == 0 || old(buffer).len() < limit)),
        match written {
            Some(count) => {
                &&& count == if input.len() <= limit as int - old(buffer).len() { input.len() as int }
                    else { limit as int - old(buffer).len() }
                &&& count <= input.len()
                &&& final(buffer)@ == old(buffer)@ + input@.take(count as int)
                &&& final(buffer).len() <= limit
            },
            None => final(buffer)@ == old(buffer)@,
        },
{
    if buffer.len() > limit || (buffer.len() == limit && !input.is_empty()) {
        return None;
    }
    let count = input.len().min(limit - buffer.len());
    let (prefix, _) = input.split_at(count);
    buffer.extend_from_slice(prefix);
    Some(count)
}
}

/// Capture one stream without accepting more bytes than the caller can return.
#[cfg(not(verus_keep_ghost))]
struct Stream {
    bytes: Vec<u8>,
    limit: usize,
}

#[cfg(not(verus_keep_ghost))]
impl Write for Stream {
    // verus-boundary c9a1dc3fd3afa7f4011f2e2b894c67343a68f5285c3ac34bf3aeff3134e28b99 Implement std::io::Write using the proved append_output bound.
    fn write(&mut self, input: &[u8]) -> io::Result<usize> {
        append_output(&mut self.bytes, input, self.limit)
            .ok_or_else(|| io::Error::new(io::ErrorKind::FileTooLarge, "gh output limit exceeded"))
    }

    // verus-boundary 59b864887d118afab03a745e4e66878bb5f8ed718132c9e84d489cfba16b98b1 A memory buffer has no external flush operation.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

verus! {
pub(crate) struct Call {
    pub child_pid: u32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub exit_code: Option<u32>,
    pub signal: Option<i32>,
    pub failure: Option<String>,
    pub timed_out: bool,
}

/// A cancelled command still has a receipt. Only a completed reap followed
/// by confirmed group absence can resolve a possible exit race.
pub(crate) fn finish_call(mut call: Call, cancellation: Option<String>, exit_race: bool,
                           cleanup: Option<String>) -> (out: Call)
    ensures
        out.child_pid == call.child_pid,
        out.stdout@ == call.stdout@,
        out.stderr@ == call.stderr@,
        out.exit_code == call.exit_code,
        out.signal == call.signal,
        out.timed_out == call.timed_out,
        out.failure.is_none() == (call.failure.is_none() && cancellation.is_none() && cleanup.is_none()),
        match call.failure {
            Some(first) => match out.failure {
                Some(message) => {
                    let extra = if exit_race && cleanup.is_none() { None } else { cancellation };
                    message@ == first@ + suffix(extra) + suffix(cleanup)
                },
                None => false,
            },
            None => match cancellation {
                Some(err) => out.failure matches Some(m) && m@ == err@ + suffix(cleanup),
                None => out.failure == cleanup,
            },
        },
{
    if !exit_race || cleanup.is_some() || call.failure.is_none() {
        call.failure = append_failure(call.failure, cancellation);
    }
    call.failure = append_failure(call.failure, cleanup);
    call
}

pub(crate) open spec fn suffix(issue: Option<String>) -> Seq<char> {
    match issue { None => Seq::empty(), Some(e) => "; "@ + e@ }
}

fn append_failure(first: Option<String>, next: Option<String>) -> (out: Option<String>)
    ensures match first {
        None => out == next,
        Some(message) => out matches Some(s) && s@ == message@ + suffix(next),
    },
{
    let Some(mut message) = first else { return next; };
    if let Some(detail) = next {
        message.push_str("; ");
        message.push_str(detail.as_str());
    }
    Some(message)
}

/// A later exit is not evidence that the child had already exited when
/// cancellation failed. Only the immediate observation can resolve the race.
/// The caller supplies the wait bounded by the remainder of the same deadline.
pub(crate) fn after_denial<S,E,F: FnOnce() -> Result<S,E>>(
    immediate: Result<Option<S>,E>, darwin: bool, denied: bool, missing: bool, wait_remaining: F,
) -> (out: (Result<S,E>,bool))
    requires immediate matches Ok(None) ==> wait_remaining.requires(()),
    ensures match immediate {
        Ok(Some(status)) => out == (Ok::<S,E>(status), missing || (darwin && denied)),
        Ok(None) => !out.1 && wait_remaining.ensures((), out.0),
        Err(e) => out == (Err::<S,E>(e), false),
    },
{
    match immediate {
        Ok(Some(status)) => (Ok(status), possible_exit_race(darwin, denied, missing)),
        Ok(None) => (wait_remaining(), false),
        Err(e) => (Err(e), false),
    }
}

pub(crate) fn possible_exit_race(darwin: bool, denied: bool, missing: bool) -> (possible: bool)
    ensures possible == (missing || (darwin && denied)),
{
    missing || (darwin && denied)
}

pub(crate) fn is_run_watch(args: &[String]) -> (watch: bool)
    ensures watch == (args.len() >= 2 && args@[0]@ == "run"@ && args@[1]@ == "watch"@),
{
    args.len() >= 2 && args[0] == "run".to_string() && args[1] == "watch".to_string()
}

/// The configured API and watch limits fit in nanoseconds (at most one day).
/// A run watch owns the remaining operation budget. Other calls are API capped.
pub(crate) struct CommandPlan {
    pub timeout_ns: u64,
    pub watching: bool,
    pub creating: bool,
    pub ignore_body: bool,
    pub graphql: bool,
}

pub(crate) fn command_plan(args: &[String], no_deadline: bool, remaining: u128, api: u128)
    -> (plan: Result<CommandPlan, &'static str>)
    requires remaining <= u64::MAX, 0 < api <= u64::MAX,
    ensures
        plan.is_err() == (!no_deadline && remaining == 0),
        match plan {
            Err(e) => e@ == "operation deadline reached; remote result remains unverified"@,
            Ok(p) => {
                let watch = args.len() >= 2 && args@[0]@ == "run"@ && args@[1]@ == "watch"@;
                let pr = args.len() >= 2 && args@[0]@ == "pr"@;
                &&& p.watching == watch
                &&& p.creating == (pr && args@[1]@ == "create"@)
                &&& p.ignore_body == (watch || (pr && args@[1]@ == "merge"@))
                &&& p.graphql == (args.len() >= 2 && args@[1]@ == "graphql"@)
                &&& p.timeout_ns > 0
                &&& p.timeout_ns as int == (if no_deadline || (!watch && api < remaining) {
                    api as int
                } else { remaining as int })
            },
        },
{
    let available = if no_deadline { api } else { remaining };
    if available == 0 {
        return Err("operation deadline reached; remote result remains unverified");
    }
    let watching = is_run_watch(args);
    let pr = args.len() >= 2 && args[0] == "pr".to_string();
    let timeout = if !watching && available > api { api } else { available };
    Ok(CommandPlan {
        timeout_ns: timeout as u64,
        watching,
        creating: pr && args[1] == "create".to_string(),
        ignore_body: watching || (pr && args[1] == "merge".to_string()),
        graphql: args.len() >= 2 && args[1] == "graphql".to_string(),
    })
}

/// Credential lookup consumes the same deadline as the command.
pub(crate) fn launch_window(remaining: u128) -> (result: Result<u64, &'static str>)
    requires remaining <= u64::MAX,
    ensures result == if remaining == 0 { Err("GitHub command deadline reached") }
        else { Ok(remaining as u64) },
{
    if remaining == 0 { Err("GitHub command deadline reached") }
    else { Ok(remaining as u64) }
}
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 0e964933df7790535cbd9a615137a246edad2f0b858696e1e689c93c8e73f1ce Run the process group, report immediate and bounded waits to after_denial and retain the status and streams in finish_call.
pub(crate) fn run(
    root: &Path,
    executable: &Path,
    args: &[String],
    environment: &BTreeMap<String, String>,
    input: &[u8],
    timeout: Duration,
    limit: usize,
) -> io::Result<Call> {
    let started = Instant::now();
    let mut job = Exec::cmd(executable)
        .args(args)
        .cwd(root)
        .env_clear()
        .env_extend(environment)
        .setpgid()
        .stdin(input.to_vec())
        .stdout(if is_run_watch(args) {
            Redirection::Null // gh repaints progress on stdout throughout the wait.
        } else {
            Redirection::Pipe
        })
        .stderr(Redirection::Pipe)
        .start()?;
    let mut stdout = Stream {
        bytes: Vec::new(),
        limit,
    };
    let mut stderr = Stream {
        bytes: Vec::new(),
        limit,
    };
    let result = (|| {
        job.communicate()?
            .limit_time(timeout.saturating_sub(started.elapsed()))
            .read_to(&mut stdout, &mut stderr)?;
        group::wait(job.pid(), started + timeout)
    })();
    let timed_out = result
        .as_ref()
        .is_err_and(|e| e.kind() == io::ErrorKind::TimedOut);
    let failure = result.err().map(|error| {
        if timed_out {
            "process timed out".to_string()
        } else {
            error.to_string()
        }
    });

    // Signal at most once, while the unreaped leader still pins the group.
    // Darwin can return EPERM for a group containing only the exited child.
    let cancellation = failure
        .as_ref()
        .and_then(|_| job.send_signal_group(libc::SIGKILL).err());
    // Observe once, without extending the deadline. A still-running child
    // cannot turn a denied signal into an exit race by exiting later.
    let (waited, exit_race) = if let Some(error) = &cancellation {
        after_denial(
            job.wait_timeout(Duration::ZERO),
            cfg!(target_os = "macos"),
            error.raw_os_error() == Some(libc::EPERM),
            error.raw_os_error() == Some(libc::ESRCH),
            || {
                job.wait_timeout(timeout.saturating_sub(started.elapsed()))
                    .and_then(|status| status.ok_or_else(|| io::ErrorKind::TimedOut.into()))
            },
        )
    } else {
        (job.wait(), false)
    };
    let (status, cleanup) = match waited {
        Ok(status) => (
            Some(status),
            group::verify_empty(job.pid()).err().map(|e| e.to_string()),
        ),
        Err(e) => (None, Some(format!("wait for child: {e}"))),
    };
    Ok(finish_call(
        Call {
            child_pid: job.pid(),
            stdout: stdout.bytes,
            stderr: stderr.bytes,
            exit_code: status.and_then(|status| status.code()),
            signal: status.and_then(|status| status.signal()),
            failure,
            timed_out,
        },
        cancellation.map(|e| format!("cancel process group: {e}")),
        exit_race,
        cleanup,
    ))
}

#[cfg(test)]
#[test]
fn flushing_a_bounded_memory_stream_preserves_short_writes_and_the_limit() {
    let mut stream = Stream {
        bytes: Vec::new(),
        limit: 2,
    };
    stream.flush().unwrap();
    assert_eq!((stream.bytes.len(), stream.limit), (0, 2));
    assert_eq!(stream.write(&[0xff, 0, 1]).unwrap(), 2);
    stream.flush().unwrap();
    stream.flush().unwrap();
    assert_eq!(stream.bytes, [0xff, 0]);
    assert_eq!(stream.limit, 2);
    assert_eq!(stream.write(&[]).unwrap(), 0);
    assert_eq!(
        stream.write(&[1]).unwrap_err().kind(),
        io::ErrorKind::FileTooLarge
    );
}
