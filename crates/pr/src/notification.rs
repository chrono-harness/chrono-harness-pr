//! One GitHub event on the caller's input stream may wake a pending query. The final
//! state is read independently from GitHub for the original PR and commit.
#[cfg(not(verus_keep_ghost))]
use serde_json::Value;
#[cfg(not(verus_keep_ghost))]
use std::{
    fs::File,
    io::{self, BufRead, BufReader, IsTerminal},
    os::fd::{AsFd, AsRawFd},
    time::Instant,
};

#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
fn stdin_end(received: bool, partial: bool) -> (reason: &'static str)
    ensures reason@ == (if partial { "incomplete_event"@ }
        else if received { "stream_ended"@ } else { "no_events"@ }),
{
    if partial { "incomplete_event" } else if received { "stream_ended" } else { "no_events" }
}

/// Zero monotonic time remaining is the only deadline observation. A poll timeout
/// wakes the reader to check the clock again, including when the wait was capped.
pub fn poll_timeout(remaining_ns: u128) -> (timeout: Option<i32>)
    ensures
        timeout.is_none() == (remaining_ns == 0),
        match timeout {
            Some(ms) => 0 < ms && (ms as int - 1) * 1_000_000 < remaining_ns
                && (ms == i32::MAX || remaining_ns <= ms as int * 1_000_000),
            None => true,
        },
{
    if remaining_ns == 0 { return None; }
    if remaining_ns >= i32::MAX as u128 * 1_000_000 { return Some(i32::MAX); }
    Some(((remaining_ns - 1) / 1_000_000 + 1) as i32)
}

/// POSIX poll accepts -1 for a wait that only file-descriptor events can release.
pub fn notification_timeout(remaining_ns: Option<u128>) -> (timeout: Option<i32>)
    ensures
        remaining_ns.is_none() ==> timeout == Some(-1i32),
        remaining_ns.is_some() ==> (timeout.is_none() == (remaining_ns.unwrap() == 0)),
        remaining_ns.is_some() && timeout.is_some() ==> timeout.unwrap() > 0,
{
    match remaining_ns {
        None => Some(-1),
        Some(ns) => poll_timeout(ns),
    }
}

pub enum FramePart<'a> {
    EndOfStream,
    AboveLimit,
    Bytes { payload: &'a [u8], consumed: usize, complete: bool },
}

/// LF terminates the current frame. Bytes after it stay in the input buffer.
pub fn frame_part(bytes: &[u8], retained: usize, limit: usize) -> (part: FramePart<'_>)
    ensures
        (part is EndOfStream) == bytes.is_empty(),
        match part {
            FramePart::EndOfStream => true,
            FramePart::AboveLimit => {
                &&& !bytes.is_empty()
                &&& forall|i: int| 0 <= i < bytes.len() && retained as int + i <= limit ==>
                    #[trigger] bytes@[i] != 10u8
                &&& retained as int + bytes.len() > limit
            },
            FramePart::Bytes { payload, consumed, complete } => {
                &&& !bytes.is_empty()
                &&& retained as int + payload.len() <= limit
                &&& consumed == payload.len() as int + if complete { 1int } else { 0int }
                &&& consumed <= bytes.len()
                &&& payload@ == bytes@.take(payload.len() as int)
                &&& forall|i: int| 0 <= i < payload.len() ==> #[trigger] bytes@[i] != 10u8
                &&& if complete { bytes@[payload.len() as int] == 10u8 } else { consumed == bytes.len() }
            },
        },
{
    if bytes.is_empty() { return FramePart::EndOfStream; }
    if retained > limit { return FramePart::AboveLimit; }
    let room = limit - retained;
    let mut i = 0;
    while i < bytes.len()
        invariant
            0 <= i <= bytes.len(), i <= room, room == limit - retained,
            forall|j: int| 0 <= j < i ==> #[trigger] bytes@[j] != 10u8,
        decreases bytes.len() - i,
    {
        if bytes[i] == 10u8 {
            let (payload, _) = bytes.split_at(i);
            return FramePart::Bytes { payload, consumed: i + 1, complete: true };
        }
        if i == room { return FramePart::AboveLimit; }
        i += 1;
    }
    FramePart::Bytes { payload: bytes, consumed: i, complete: false }
}
}

/// Keep the unread suffix when a single pipe write contains several deliveries.
#[cfg(not(verus_keep_ghost))]
pub(crate) struct Frames {
    input: BufReader<File>,
    received_event: bool,
    deadline: Option<Instant>,
    limit: usize,
}

#[cfg(not(verus_keep_ghost))]
impl Frames {
    // verus-boundary c84593d2eec7eb6a350337b39b237ddbbf5a8cd0322227d6d002e9a1355d2632 Open the noninteractive notification stream.
    pub(crate) fn stdin(deadline: Option<Instant>, limit: usize) -> Result<Self, String> {
        let stdin = io::stdin();
        if stdin.is_terminal() {
            return Err("watch requires a GitHub notification stream on stdin".into());
        }
        let fd = stdin
            .as_fd()
            .try_clone_to_owned()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            input: BufReader::new(File::from(fd)),
            received_event: false,
            deadline,
            limit,
        })
    }

    // verus-boundary c31221d9525bdd69b23f211eecec586ed3664512dcdb96f888c4e0b8c6d8d4b3 Poll stdin and decode bounded frames under notification_timeout and frame_part.
    pub(crate) fn next(&mut self, receipt: &mut Value) -> Result<Value, String> {
        let mut frame = Vec::new();
        loop {
            let remaining = self.deadline.map(|deadline| {
                deadline
                    .saturating_duration_since(Instant::now())
                    .as_nanos()
            });
            let Some(millis) = notification_timeout(remaining) else {
                receipt["notification_deadline_reached"] = Value::Bool(true);
                return Err("completion notification deadline reached".into());
            };
            if self.input.buffer().is_empty() {
                let mut fd = libc::pollfd {
                    fd: self.input.get_ref().as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                };
                match unsafe { libc::poll(&mut fd, 1, millis) } {
                    -1 => {
                        let error = io::Error::last_os_error();
                        if error.kind() == io::ErrorKind::Interrupted {
                            continue;
                        }
                        return Err(error.to_string());
                    }
                    0 => continue,
                    _ => {}
                }
            }
            let bytes = match self.input.fill_buf() {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error.to_string()),
            };
            let (consumed, complete) = match frame_part(bytes, frame.len(), self.limit) {
                FramePart::EndOfStream => {
                    let reason = stdin_end(self.received_event, !frame.is_empty());
                    receipt["notification_input"] = Value::String(reason.into());
                    return Err(match reason {
                        "incomplete_event" => "stdin closed inside a GitHub notification before the terminating newline",
                        "stream_ended" => "GitHub notification stream on stdin ended while waiting",
                        _ => "no GitHub notifications on stdin; connect a JSONL stream or use run-watch --run ID --head-sha SHA for a known Actions run",
                    }.into());
                }
                FramePart::AboveLimit => {
                    return Err(format!(
                        "completion notification exceeds output_limit_bytes={}",
                        self.limit
                    ));
                }
                FramePart::Bytes {
                    payload,
                    consumed,
                    complete,
                } => {
                    frame.extend_from_slice(payload);
                    (consumed, complete)
                }
            };
            self.input.consume(consumed);
            if complete {
                self.received_event = true;
                return crate::snapshot::response(&frame);
            }
        }
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary fdd1e0859b460f3042ac4048b9b0ac49e9eebd6d878c2d29acfa8cb006c36775 Decode event JSON for pr_notice and the workflow and branch predicates.
pub(crate) fn pr_event(
    body: &Value,
    repository: &str,
    base: &str,
    pr: &crate::snapshot::Snapshot,
) -> Option<Value> {
    let event_repo = body.pointer("/repository/full_name")?.as_str()?;
    let head = pr.head.as_str();
    let number = pr.number;
    let required_suites = &pr.required_suite_ids;
    use crate::verified_snapshot::{self, PrNotice, PushedBranch, WatchedBranch};
    let head_ref = WatchedBranch {
        repository: &pr.head_repository,
        branch: &pr.branch,
        oid: head,
    };
    let base_ref = WatchedBranch {
        repository,
        branch: base,
        oid: &pr.base_oid,
    };
    let branch = body["ref"]
        .as_str()
        .and_then(|r| r.strip_prefix("refs/heads/"));
    let identity = match verified_snapshot::pr_notice(
        branch.is_some(),
        event_repo,
        repository,
        body["action"].as_str().unwrap_or(""),
    ) {
        PrNotice::Push => {
            let before = body["before"].as_str()?;
            let after = body["after"].as_str()?;
            let role = match verified_snapshot::pushed_branch(
                &head_ref, &base_ref, event_repo, branch?, before, after,
            )? {
                PushedBranch::Head => "head",
                PushedBranch::Base => "base",
            };
            serde_json::json!({"event":"push","role":role,"repository":event_repo,"ref":body["ref"],"before":before,"after":after})
        }
        PrNotice::WorkflowCompleted => {
            let run = &body["workflow_run"];
            if !verified_snapshot::pr_workflow_completed(
                run["event"].as_str()?,
                run["status"].as_str()?,
                run["head_sha"].as_str()?,
                head,
            ) {
                return None;
            }
            let items = run["pull_requests"].as_array()?;
            let matching_pr = items.iter().any(|item| {
                verified_snapshot::matches_pr_number(item["number"].as_u64(), number)
                    && item["head"]["sha"]
                        .as_str()
                        .is_some_and(|observed| verified_snapshot::same_text(observed, head))
            });
            let matching_suite = run["check_suite_id"]
                .as_u64()
                .is_some_and(|id| required_suites.contains(&id));
            if !verified_snapshot::notification_belongs(
                items.is_empty(),
                matching_pr,
                matching_suite,
            ) {
                return None;
            }
            let id = verified_snapshot::positive_id(run["id"].as_u64())?;
            let mut completion = serde_json::json!({"event":"workflow_run.completed","run_id":id});
            if let Some(attempt) = run.get("run_attempt") {
                completion["run_attempt"] =
                    verified_snapshot::positive_id(attempt.as_u64())?.into();
            }
            completion
        }
        PrNotice::Synchronized => {
            let notice = &body["pull_request"];
            let after = body["after"].as_str()?;
            if !verified_snapshot::synchronized_head(
                number,
                notice["number"].as_u64()?,
                &head_ref,
                &base_ref,
                notice.pointer("/head/repo/full_name")?.as_str()?,
                notice["head"]["ref"].as_str()?,
                notice.pointer("/base/repo/full_name")?.as_str()?,
                notice["base"]["ref"].as_str()?,
                body["before"].as_str()?,
                after,
                notice["head"]["sha"].as_str()?,
            ) {
                return None;
            }
            serde_json::json!({"event":"pull_request.synchronize","role":"head","before":head,"after":after})
        }
        PrNotice::Closed => {
            let pr = &body["pull_request"];
            if !verified_snapshot::pr_closed_notice(
                pr["state"].as_str()?,
                pr["number"].as_u64(),
                number,
                pr["head"]["sha"].as_str()?,
                head,
            ) {
                return None;
            }
            serde_json::json!({"event":"pull_request.closed"})
        }
        PrNotice::Ignored => return None,
    };
    Some(identity)
}
