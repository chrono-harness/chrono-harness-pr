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

pub(crate) open spec fn reported(first: Option<String>, cancellation: Option<String>,
    exit_race: bool, cleanup: Option<String>, failure: Option<String>) -> bool
{
    match first {
        Some(primary) => match failure {
            Some(message) => {
                let extra = if exit_race && cleanup.is_none() { None } else { cancellation };
                message@ == primary@ + suffix(extra) + suffix(cleanup)
            },
            None => false,
        },
        None => match cancellation {
            Some(err) => failure matches Some(m) && m@ == err@ + suffix(cleanup),
            None => failure == cleanup,
        },
    }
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
        reported(call.failure, cancellation, exit_race, cleanup, out.failure),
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

pub(crate) type Status = (Option<u32>, Option<i32>);
type Waited = Result<Status, String>;
type Refusal = (String, bool, bool);
type Reaped = (Waited, Option<String>, bool);
type Transfer = Result<(), (bool, String)>;

pub(crate) open spec fn captured(observed: Transfer, out: Call) -> bool {
    match observed {
        Ok(()) => !out.timed_out && out.failure.is_none(),
        Err((timeout, e)) => out.timed_out == timeout && (out.failure matches Some(m)
            && m@ == (if timeout { "process timed out"@ } else { e@ })),
    }
}

/// Communication and group quiescence share the original deadline. A transport
/// error is final even if a later observation would see an empty group.
pub(crate) fn capture<D, G: FnOnce(u32, D) -> Transfer>(
    pid: u32, stdout: Vec<u8>, stderr: Vec<u8>, transfer: Transfer, deadline: D, group: G,
) -> (out: Call)
    requires transfer.is_ok() ==> group.requires((pid, deadline)),
    ensures
        out.child_pid == pid, out.stdout@ == stdout@, out.stderr@ == stderr@,
        out.exit_code.is_none(), out.signal.is_none(),
        if transfer.is_err() { captured(transfer, out) } else { exists|observed: Transfer|
            #[trigger] group.ensures((pid, deadline), observed) && captured(observed, out) },
{
    let observed = match transfer {
        Ok(()) => group(pid, deadline),
        Err(e) => Err(e),
    };
    let (timed_out, failure) = match observed {
        Ok(()) => (false, None),
        Err((true, _)) => (true, Some("process timed out".to_string())),
        Err((false, reason)) => (false, Some(reason)),
    };
    Call { child_pid: pid, stdout, stderr, exit_code: None, signal: None, failure, timed_out }
}

/// The job is threaded through one-shot callbacks. The leader pins the group
/// until a wait succeeds. Never send a second signal after a refused attempt.
pub(crate) fn reap<J, D, C, W, I, R>(
    call: &Call, job: J, deadline: D, darwin: bool, cancel: C, wait: W, immediate: I, remaining: R,
) -> (out: Reaped)
    where C: FnOnce(J) -> (J, Option<Refusal>),
          W: FnOnce(J) -> Waited,
          I: FnOnce(J) -> (J, Result<Option<Status>, String>),
          R: FnOnce(J, D) -> Waited,
    requires
        call.failure.is_some() ==> cancel.requires((job,)),
        forall|j: J| wait.requires((j,)),
        forall|j: J| immediate.requires((j,)),
        forall|j: J| remaining.requires((j, deadline)),
    ensures
        if call.failure.is_none() {
            wait.ensures((job,), out.0) && out.1.is_none() && !out.2
        } else {
            exists|attempt: (J, Option<Refusal>)|
                #[trigger] cancel.ensures((job,), attempt) && match attempt.1 {
                    None => wait.ensures((attempt.0,), out.0) && out.1.is_none() && !out.2,
                    Some((message, denied, missing)) => out.1 == Some(message)
                        && exists|seen: (J, Result<Option<Status>, String>)|
                            #[trigger] immediate.ensures((attempt.0,), seen) && match seen.1 {
                                Ok(Some(status)) => out.0 == Ok::<Status, String>(status)
                                    && out.2 == (missing || (darwin && denied)),
                                Ok(None) => !out.2 && remaining.ensures((seen.0, deadline), out.0),
                                Err(e) => out.0 == Err::<Status, String>(e) && !out.2,
                            },
                }
        },
{
    if call.failure.is_none() { return (wait(job), None, false); }
    let attempt = cancel(job);
    assert(cancel.ensures((job,), attempt));
    let (leader, refused) = attempt;
    let Some((message, denied, missing)) = refused else {
        return (wait(leader), None, false);
    };
    let seen = immediate(leader);
    assert(immediate.ensures((leader,), seen));
    let (child, observation) = seen;
    let pending = || -> (result: Waited)
        ensures remaining.ensures((child, deadline), result),
        { remaining(child, deadline) };
    let (status, race) = after_denial(observation, darwin, denied, missing, pending);
    (status, Some(message), race)
}

/// Only a successful reap admits a group probe. Never synthesize a status on
/// a wait error, or discard a cancellation error on the basis of a late exit.
pub(crate) fn receipt<V: FnOnce(u32) -> Option<String>>(
    mut call: Call, result: Reaped, verify_empty: V,
) -> (out: Call)
    requires result.0.is_ok() ==> verify_empty.requires((call.child_pid,)),
    ensures
        out.child_pid == call.child_pid, out.stdout@ == call.stdout@, out.stderr@ == call.stderr@,
        out.timed_out == call.timed_out,
        match result.0 {
            Ok((exit, signal)) => out.exit_code == exit && out.signal == signal
                && exists|cleanup: Option<String>|
                    #[trigger] verify_empty.ensures((call.child_pid,), cleanup)
                    && reported(call.failure, result.1, result.2, cleanup, out.failure),
            Err(e) => out.exit_code.is_none() && out.signal.is_none()
                && reported(call.failure, result.1, false, Some(e), out.failure),
        },
{
    let (waited, cancellation, exit_race) = result;
    let cleanup = match waited {
        Ok((code, signal)) => {
            call.exit_code = code;
            call.signal = signal;
            verify_empty(call.child_pid)
        },
        Err(error) => {
            call.exit_code = None;
            call.signal = None;
            Some(error)
        },
    };
    finish_call(call, cancellation, exit_race, cleanup)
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
// verus-boundary 4cd1ce4c7d8fc65d1038072cb239c467b96799a5e5d0b16f13f3c3afe7f3886c Start the external job and supply IO, clock, errno and status observations to capture, reap and receipt.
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
    let pid = job.pid();
    let window = (started, timeout);
    let failure = |e: io::Error| (e.kind() == io::ErrorKind::TimedOut, e.to_string());
    let transfer = job
        .communicate()
        .and_then(|communication| {
            communication
                .limit_time(timeout.saturating_sub(started.elapsed()))
                .read_to(&mut stdout, &mut stderr)
        })
        .map_err(failure);
    let call = capture(
        pid,
        stdout.bytes,
        stderr.bytes,
        transfer,
        window,
        |group, (start, limit)| group::wait(group, start + limit).map_err(failure),
    );
    let wait_error = |e: io::Error| format!("wait for child: {e}");
    let result = reap(
        &call,
        &mut job,
        window,
        cfg!(target_os = "macos"),
        |leader| {
            let refused = leader.send_signal_group(libc::SIGKILL).err().map(|e| {
                (
                    format!("cancel process group: {e}"),
                    e.raw_os_error() == Some(libc::EPERM),
                    e.raw_os_error() == Some(libc::ESRCH),
                )
            });
            (leader, refused)
        },
        |leader| {
            leader
                .wait()
                .map(|s| (s.code(), s.signal()))
                .map_err(wait_error)
        },
        |leader| {
            let observed = leader
                .wait_timeout(Duration::ZERO)
                .map(|status| status.map(|s| (s.code(), s.signal())))
                .map_err(wait_error);
            (leader, observed)
        },
        |leader, (start, limit)| {
            leader
                .wait_timeout(limit.saturating_sub(start.elapsed()))
                .and_then(|status| status.ok_or_else(|| io::ErrorKind::TimedOut.into()))
                .map(|s| (s.code(), s.signal()))
                .map_err(wait_error)
        },
    );
    Ok(receipt(call, result, |group| {
        group::verify_empty(group).err().map(|e| e.to_string())
    }))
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

#[cfg(test)]
#[test]
fn late_exit_preserves_the_refused_cancellation_and_both_streams() {
    let call = capture(
        19,
        vec![255, 0],
        vec![42],
        Err((true, "io".into())),
        71,
        |_, _| panic!("group wait after communication error"),
    );
    let reaped = reap(
        &call,
        1,
        71,
        true,
        |job| {
            assert_eq!(job, 1);
            (2, Some(("denied".into(), true, false)))
        },
        |_| panic!("unbounded wait after refusal"),
        |job| {
            assert_eq!(job, 2);
            (3, Ok(None))
        },
        |job, deadline| {
            assert_eq!((job, deadline), (3, 71));
            Ok((Some(0), None))
        },
    );
    let mut probed = false;
    let out = receipt(call, reaped, |pid| {
        assert_eq!(pid, 19);
        probed = true;
        None
    });
    assert!(probed && out.timed_out);
    assert_eq!(out.failure.as_deref(), Some("process timed out; denied"));
    assert_eq!(
        (out.child_pid, out.exit_code, out.signal),
        (19, Some(0), None)
    );
    assert_eq!(out.stdout, [255, 0]);
    assert_eq!(out.stderr, [42]);
}

#[cfg(test)]
#[test]
fn probe_only_a_reaped_leader_and_require_immediate_exit_for_a_race() {
    for (transfer, cancel, immediate, waited, cleanup, expected) in [
        (None, false, false, true, false, None),
        (None, false, false, false, false, Some("wait")),
        (Some("group"), false, false, true, false, Some("group")),
        (Some("group"), true, true, true, false, Some("group")),
        (
            Some("group"),
            true,
            true,
            true,
            true,
            Some("group; denied; live"),
        ),
        (
            Some("group"),
            true,
            true,
            false,
            false,
            Some("group; denied; wait"),
        ),
    ] {
        let group = transfer.map_or(Ok(()), |e| Err((false, e.to_string())));
        let call = capture(7, vec![], vec![], Ok(()), 99, |pid, deadline| {
            assert_eq!((pid, deadline), (7, 99));
            group
        });
        let status = if waited {
            Ok((None, Some(9)))
        } else {
            Err("wait".to_string())
        };
        let mut cancelled = false;
        let mut checked = false;
        let result = reap(
            &call,
            0,
            99,
            true,
            |job| {
                assert_eq!(job, 0);
                cancelled = true;
                (1, cancel.then(|| ("denied".to_string(), true, false)))
            },
            |job| {
                assert!(!immediate);
                assert_eq!(job, i32::from(transfer.is_some()));
                status.clone()
            },
            |job| {
                assert!(immediate);
                assert_eq!(job, 1);
                (2, status.clone().map(Some))
            },
            |_, _| panic!("second observation after terminal wait"),
        );
        let out = receipt(call, result, |pid| {
            assert_eq!(pid, 7);
            checked = true;
            cleanup.then(|| "live".to_string())
        });
        assert_eq!(cancelled, transfer.is_some());
        assert_eq!(checked, waited);
        assert_eq!(out.failure.as_deref(), expected);
        assert_eq!((out.exit_code, out.signal), (None, waited.then_some(9)));
        assert!(!out.timed_out);
    }
}
