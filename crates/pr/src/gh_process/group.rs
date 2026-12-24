//! Wait on the process group created for this gh invocation. The direct child
//! stays unreaped throughout observation, pinning its PID and group identity.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
fn live_in_group(same_group: bool, exited: bool) -> (live: bool)
    ensures live == (same_group && !exited),
{ same_group && !exited }

/// The first round waits for the leader. Later rounds use the last observed
/// member, even when a new observation returns the same numeric PID.
pub(crate) fn wait_round<D: Copy, S, E, W, I>(
    group: i32, member: Option<i32>, deadline: D, wait_exit: W, inventory: I,
) -> (out: Result<Option<i32>, E>)
    where W: FnOnce(i32, i32, D) -> Result<S, E>,
          I: FnOnce(S, i32, D) -> Result<Option<i32>, E>,
    requires
        wait_exit.requires((member.unwrap_or(group), group, deadline)),
        forall|exit: S| inventory.requires((exit, group, deadline)),
    ensures
        observed_round(group, member, deadline, wait_exit, inventory, out),
{
    let pid = member.unwrap_or(group);
    let waited = wait_exit(pid, group, deadline);
    assert(wait_exit.ensures((pid, group, deadline), waited));
    match waited {
        Err(error) => Err(error),
        Ok(exit) => inventory(exit, group, deadline),
    }
}

#[verifier::prophetic]
pub(crate) open spec fn observed_round<D, S, E, W, I>(
    group: i32, member: Option<i32>, deadline: D, wait_exit: W, inventory: I,
    result: Result<Option<i32>, E>,
) -> bool
    where W: FnOnce(i32, i32, D) -> Result<S, E>,
          I: FnOnce(S, i32, D) -> Result<Option<i32>, E>,
{
    exists|pid: i32, waited: Result<S, E>|
        #[trigger] wait_exit.ensures((pid, group, deadline), waited)
        && pid == member.unwrap_or(group)
        && match waited {
            Err(e) => result == Err::<Option<i32>, E>(e),
            Ok(exit) => inventory.ensures((exit, group, deadline), result),
        }
}

pub(crate) open spec fn target_at<E>(rounds: Seq<Result<Option<i32>, E>>, i: int) -> Option<i32>
    recommends 0 <= i <= rounds.len(),
{
    if i == 0 { None } else { match rounds[i - 1] { Ok(next) => next, Err(_) => None } }
}

#[verifier::prophetic]
pub(crate) open spec fn live_prefix<D, S, E, W, I>(
    group: i32, deadline: D, wait_exit: W, inventory: I, rounds: Seq<Result<Option<i32>, E>>,
) -> bool
    where W: Fn(i32, i32, D) -> Result<S, E>,
          I: Fn(S, i32, D) -> Result<Option<i32>, E>,
{
    forall|i: int| 0 <= i < rounds.len() ==> {
        &&& #[trigger] rounds[i] matches Ok(Some(_))
        &&& observed_round(group, target_at(rounds, i), deadline, wait_exit, inventory, rounds[i])
    }
}

/// Only a live member permits another round. Progress depends on the OS and clock.
#[verifier::exec_allows_no_decreases_clause]
pub(crate) fn wait_with<D: Copy, S, E, W, I>(
    group: i32, deadline: D, wait_exit: W, inventory: I,
) -> (out: Result<(), E>)
    where W: Fn(i32, i32, D) -> Result<S, E> + Copy,
          I: Fn(S, i32, D) -> Result<Option<i32>, E> + Copy,
    requires
        forall|pid: i32| wait_exit.requires((pid, group, deadline)),
        forall|exit: S| inventory.requires((exit, group, deadline)),
    ensures
        exists|prefix: Seq<Result<Option<i32>, E>>| {
            &&& #[trigger] live_prefix(group, deadline, wait_exit, inventory, prefix)
            &&& observed_round(group, target_at(prefix, prefix.len() as int), deadline,
                wait_exit, inventory, match out { Ok(()) => Ok(None), Err(e) => Err(e) })
        },
{
    let mut member = None;
    let ghost mut rounds = Seq::<Result<Option<i32>, E>>::empty();
    loop
        invariant
            forall|pid: i32| wait_exit.requires((pid, group, deadline)),
            forall|exit: S| inventory.requires((exit, group, deadline)),
            live_prefix(group, deadline, wait_exit, inventory, rounds),
            member == target_at(rounds, rounds.len() as int),
    {
        let result = wait_round(group, member, deadline, wait_exit, inventory);
        let ghost prefix = rounds;
        // Record terminal observations too. Continuing after one violates live_prefix.
        proof { rounds = prefix.push(result); }
        match result {
            Err(error) => return Err(error),
            Ok(None) => return Ok(()),
            Ok(Some(pid)) => {
                proof {
                    assert forall|i: int| 0 <= i < rounds.len() implies
                        observed_round(group, target_at(rounds, i), deadline, wait_exit, inventory,
                            #[trigger] rounds[i]) && (rounds[i] matches Ok(Some(_))) by {
                        assert(target_at(rounds, i) == target_at(prefix, i));
                        if i < prefix.len() { assert(rounds[i] == prefix[i]); }
                    }
                }
                member = Some(pid);
            }
        }
    }
}

fn group_membership(observed: i32, group: i32, missing: bool) -> (member: Option<bool>)
    ensures
        member.is_none() == (observed < 0 && !missing),
        (member == Some(true)) == (observed >= 0 && observed == group),
{
    if observed >= 0 { Some(observed == group) }
    else if missing { Some(false) }
    else { None }
}

/// Only a failed lookup reporting ESRCH confirms an empty process group.
pub fn confirmed_absent(result: i32, missing: bool) -> (absent: bool)
    ensures absent == (result < 0 && missing),
{
    result < 0 && missing
}

/// A positive poll count alone may indicate an error or an unrelated event.
pub fn observed_pidfd_event(count: i32, returned: i16, requested: i16, hangup: i16) -> (observed: bool)
    ensures observed == (count > 0 && (returned & (requested | hangup)) != 0),
{
    count > 0 && (returned & (requested | hangup)) != 0
}

/// Keep the opened descriptor alive during the group lookup and the entire wait.
pub(crate) fn with_subscription<F, E, M, W>(
    pid: i32, group: i32, opened: Result<F, (Option<i32>, E)>, missing: i32, member: M, wait: W,
) -> (out: Result<(), E>)
    where M: FnOnce(i32, i32) -> Result<bool, E>,
          W: FnOnce(F) -> Result<(), E>,
    requires member.requires((pid, group)), forall|fd: F| wait.requires((fd,)),
    ensures match opened {
        Err((code, error)) => out == if code == Some(missing) { Ok(()) } else { Err(error) },
        Ok(fd) => exists|lookup: Result<bool, E>|
            #[trigger] member.ensures((pid, group), lookup)
            && match lookup {
                Err(e) => out == Err::<(), E>(e),
                Ok(false) => out == Ok::<(), E>(()),
                Ok(true) => wait.ensures((fd,), out),
            },
    },
{
    let fd = match opened {
        Ok(fd) => fd,
        Err((code, error)) => return if code == Some(missing) { Ok(()) } else { Err(error) },
    };
    match member(pid, group) {
        Err(e) => Err(e),
        Ok(false) => Ok(()),
        Ok(true) => wait(fd),
    }
}
}

// Darwin returns a byte count for the list and fixed-size records for its members.
#[cfg_attr(all(target_os = "linux", not(test)), allow(dead_code))]
pub(crate) mod darwin {
    use super::live_in_group;
    #[cfg(not(verus_keep_ghost))]
    use verus_builtin_macros::verus;
    #[cfg(verus_keep_ghost)]
    use vstd::prelude::*;

    verus! {
    #[cfg_attr(test, derive(Debug, PartialEq))]
    pub(crate) enum List {
        Failed,
        Retry,
        Records(usize),
    }

    /// A completely filled buffer does not establish the end of the list.
    pub(crate) fn list_window(bytes: i32, capacity: i32) -> (action: List)
        ensures action == if bytes <= 0 { List::Failed }
            else if bytes == capacity { List::Retry }
            else { List::Records((bytes as int / 4) as usize) },
    {
        if bytes <= 0 { List::Failed }
        else if bytes == capacity { List::Retry }
        else { List::Records(bytes as usize / 4) }
    }

    /// Ignore only a process that disappeared between listing and lookup.
    pub(crate) fn live_record<E, F>(bytes: i32, expected: i32, observed: u32, group: u32,
        state: u32, zombie: u32,
        missing: i32, last_error: F) -> (out: Result<bool, E>)
        where F: FnOnce() -> (Option<i32>, E),
        requires last_error.requires(()),
        ensures if bytes == expected { out == Ok::<bool, E>(observed == group && state != zombie) }
            else { exists|error: (Option<i32>, E)|
                #[trigger] last_error.ensures((), error)
                && out == if error.0 == Some(missing) { Ok(false) } else { Err(error.1) } },
    {
        if bytes != expected {
            let (code, e) = last_error();
            return if code == Some(missing) { Ok(false) } else { Err(e) };
        }
        Ok(live_in_group(observed == group, state == zombie))
    }

    #[verifier::prophetic]
    pub(crate) open spec fn skipped<E, R>(pids: Seq<i32>, group: i32, read: R, end: int) -> bool
        where R: Fn(i32) -> Result<bool, E>,
    {
        forall|j: int| 0 <= j < end ==> #[trigger] pids[j] == group
            || read.ensures((pids[j],), Ok::<bool, E>(false))
    }

    /// Stop at the first live member or lookup error, in kernel list order.
    pub(crate) fn first_member<E, R>(pids: &[i32], group: i32, read: R)
        -> (out: Result<Option<i32>, E>)
        where R: Fn(i32) -> Result<bool, E>,
        requires forall|pid: i32| read.requires((pid,)),
        ensures match out {
            Ok(None) => skipped(pids@, group, read, pids.len() as int),
            _ => exists|i: int| 0 <= i < pids.len()
                && #[trigger] skipped(pids@, group, read, i)
                && pids[i] != group && match out {
                    Ok(Some(pid)) => pid == pids[i] && read.ensures((pid,), Ok::<bool, E>(true)),
                    Err(e) => read.ensures((pids[i],), Err::<bool, E>(e)),
                    _ => false,
                },
        },
    {
        let mut i = 0;
        while i < pids.len()
            invariant
                i <= pids.len(),
                forall|pid: i32| read.requires((pid,)),
                skipped(pids@, group, read, i as int),
            decreases pids.len() - i,
        {
            let pid = pids[i];
            if pid != group {
                match read(pid) {
                    Err(e) => return Err(e),
                    Ok(true) => return Ok(Some(pid)),
                    Ok(false) => (),
                }
            }
            i += 1;
        }
        Ok(None)
    }
    }
}

// Keep the Darwin wait policy testable without a live event queue.
#[cfg_attr(all(target_os = "linux", not(test)), allow(dead_code))]
pub(crate) mod kqueue {
    #[cfg(not(verus_keep_ghost))]
    use verus_builtin_macros::verus;
    #[cfg(verus_keep_ghost)]
    use vstd::prelude::*;

    verus! {
    /// Only the registration call observes the target PID. Never interpret
    /// a queue creation error as evidence that the process disappeared.
    pub(crate) fn subscribe<F, E, R>(opened: Result<F, E>, pid: i32, register: R)
        -> (out: Result<F, (Option<i32>, E)>)
        where R: FnOnce(&F, i32) -> Result<(), (Option<i32>, E)>,
        requires forall|fd: &F| register.requires((fd, pid)),
        ensures match opened {
            Err(e) => out == Err::<F, _>((None, e)),
            Ok(fd) => exists|reply: Result<(), (Option<i32>, E)>|
                #[trigger] register.ensures((&fd, pid), reply)
                && out == match reply { Ok(()) => Ok(fd), Err(e) => Err(e) },
        },
    {
        let fd = match opened { Ok(fd) => fd, Err(e) => return Err((None, e)) };
        match register(&fd, pid) {
            Ok(()) => Ok(fd),
            Err(e) => Err(e),
        }
    }

    type Event<E> = Result<i32, (bool, E)>;

    pub(crate) open spec fn outcome<E>(event: Event<E>, timeout: E) -> Option<Result<(), E>> {
        match event {
            Ok(n) => Some(if n > 0 { Ok(()) } else { Err(timeout) }),
            Err((interrupted, e)) => if interrupted { None } else { Some(Err(e)) },
        }
    }

    /// A blocking kevent returns a count or an error. Its timeout uses the
    /// original deadline with second and nanosecond precision on every retry.
    #[verifier::exec_allows_no_decreases_clause]
    pub(crate) fn wait_until<D: Copy, E, R, W>(
        deadline: D, timeout: E, remaining: R, wait: W,
    ) -> (out: Result<(), E>)
        where R: Fn(D) -> Result<(u64, u32), E>, W: Fn(u64, u32) -> Event<E>,
        requires
            remaining.requires((deadline,)),
            forall|secs: u64, nanos: u32| wait.requires((secs, nanos)),
        ensures
            exists|time: Result<(u64, u32), E>| #[trigger] remaining.ensures((deadline,), time)
                && match time {
                    Err(e) => out == Err::<(), E>(e),
                    Ok((secs, nanos)) => exists|reply: Event<E>|
                        #[trigger] wait.ensures((secs, nanos), reply)
                        && outcome(reply, timeout) == Some(out),
                },
    {
        let ghost mut may_retry = true;
        loop
            invariant
                remaining.requires((deadline,)),
                forall|secs: u64, nanos: u32| wait.requires((secs, nanos)),
                may_retry,
        {
            proof { may_retry = false; }
            let (seconds, nanos) = match remaining(deadline) {
                Err(e) => return Err(e),
                Ok(t) => t,
            };
            let event = wait(seconds, nanos);
            proof { may_retry = outcome(event, timeout).is_none(); }
            match event {
                Ok(count) => return if count > 0 { Ok(()) } else { Err(timeout) },
                Err((interrupted, e)) => if !interrupted { return Err(e); },
            }
        }
    }
    }
}

// Both proof roots and the Rust tests exercise this Linux policy on macOS.
#[cfg_attr(all(target_os = "macos", not(test)), allow(dead_code))]
pub(crate) mod pidfd {
    use super::observed_pidfd_event;
    #[cfg(not(verus_keep_ghost))]
    use verus_builtin_macros::verus;
    #[cfg(verus_keep_ghost)]
    use vstd::prelude::*;

    verus! {
    /// The kernel takes a signed millisecond count. Round up without overflowing.
    pub(crate) fn poll_millis(ms: u128) -> (timeout: i32)
        ensures timeout as int == if ms < i32::MAX as u128 { ms + 1 } else { i32::MAX as int },
    {
        if ms < i32::MAX as u128 { (ms as i32) + 1 } else { i32::MAX }
    }

    #[cfg_attr(test, derive(Debug, PartialEq))]
    pub(crate) enum PollFailure<E> {
        Timeout,
        Unexpected,
        System(E),
    }

    type PollResult<E> = Result<(i32, i16), (Option<i32>, E)>;

    pub(crate) open spec fn poll_outcome<E>(
        result: PollResult<E>, requested: i16, hangup: i16, interrupted: i32,
    ) -> Option<Result<(), PollFailure<E>>> {
        match result {
            Err((code, error)) => if code == Some(interrupted) { None }
                else { Some(Err(PollFailure::System(error))) },
            Ok((count, flags)) => if count == 0 { Some(Err(PollFailure::Timeout)) }
                else if count > 0 && (flags & (requested | hangup)) != 0 { Some(Ok(())) }
                else { Some(Err(PollFailure::Unexpected)) },
        }
    }

    /// Interrupted polls recalculate the remaining budget against the same deadline.
    #[verifier::exec_allows_no_decreases_clause]
    pub(crate) fn poll_until<D: Copy, E, R, P>(
        deadline: D, requested: i16, hangup: i16, interrupted: i32, remaining_ms: R, poll: P,
    ) -> (out: Result<(), PollFailure<E>>)
        where R: Fn(D) -> Result<u128, E>, P: Fn(i16, i32) -> PollResult<E>,
        requires
            remaining_ms.requires((deadline,)),
            forall|ms: i32| poll.requires((requested, ms)),
        ensures
            exists|time: Result<u128, E>| #[trigger] remaining_ms.ensures((deadline,), time)
                && match time {
                    Err(e) => out == Err::<(), PollFailure<E>>(PollFailure::System(e)),
                    Ok(ms) => exists|timeout: i32, result: PollResult<E>|
                        #[trigger] poll.ensures((requested, timeout), result)
                        && timeout as int == (if ms < i32::MAX as u128 { ms + 1 } else { i32::MAX as int })
                        && poll_outcome(result, requested, hangup, interrupted) == Some(out),
                },
    {
        let ghost mut may_retry = true;
        loop
            invariant
                remaining_ms.requires((deadline,)),
                forall|ms: i32| poll.requires((requested, ms)),
                may_retry,
        {
            // A clock error ends this wait. Only an interrupted poll permits another read.
            proof { may_retry = false; }
            let ms = match remaining_ms(deadline) {
                Err(e) => return Err(PollFailure::System(e)),
                Ok(ms) => ms,
            };
            let timeout = poll_millis(ms);
            let result = poll(requested, timeout);
            proof { may_retry = poll_outcome(result, requested, hangup, interrupted).is_none(); }
            match result {
                Err((code, e)) => {
                    if code != Some(interrupted) { return Err(PollFailure::System(e)); }
                }
                Ok((count, flags)) => {
                    if observed_pidfd_event(count, flags, requested, hangup) { return Ok(()); }
                    if count == 0 { return Err(PollFailure::Timeout); }
                    return Err(PollFailure::Unexpected);
                }
            }
        }
    }
    }
}

// A procfs PID can disappear or change group after the first lookup.
#[cfg_attr(all(not(target_os = "linux"), not(test)), allow(dead_code))]
pub(crate) mod procfs {
    use super::live_in_group;
    #[cfg(not(verus_keep_ghost))]
    use verus_builtin_macros::verus;
    #[cfg(verus_keep_ghost)]
    use vstd::prelude::*;

    verus! {
    /// The name is arbitrary bytes, including spaces and right parentheses.
    fn closing(bytes: &[u8]) -> (out: Option<usize>)
        ensures match out {
            None => forall|i: int| 0 <= i < bytes.len() ==> bytes@[i] != 41,
            Some(i) => i < bytes.len() && bytes@[i as int] == 41
                && forall|j: int| i < j < bytes.len() ==> bytes@[j] != 41,
        },
    {
        let mut i = bytes.len();
        while i > 0
            invariant i <= bytes.len(),
                forall|j: int| i <= j < bytes.len() ==> bytes@[j] != 41,
            decreases i,
        {
            i -= 1;
            if bytes[i] == b')' { return Some(i); }
        }
        None
    }

    pub(crate) open spec fn field(bytes: Seq<u8>, start: int, end: int) -> bool {
        &&& 0 <= start <= end <= bytes.len()
        &&& end == bytes.len() || bytes[end] == 32
        &&& forall|i: int| start <= i < end ==> bytes[i] != 32
    }

    /// Preserve empty fields. No separator after the last field means end of input.
    fn split(bytes: &[u8], start: usize) -> (out: (usize, usize))
        requires start <= bytes.len(),
        ensures field(bytes@, start as int, out.0 as int),
            out.1 == if out.0 == bytes.len() { out.0 as int } else { out.0 + 1 },
            out.1 <= bytes.len(),
    {
        let mut i = start;
        while i < bytes.len()
            invariant start <= i <= bytes.len(),
                forall|j: int| start <= j < i ==> bytes@[j] != 32,
            decreases bytes.len() - i,
        {
            if bytes[i] == b' ' { return (i, i + 1); }
            i += 1;
        }
        (i, i)
    }

    pub(crate) open spec fn after(end: int, len: int) -> int {
        if end == len { len } else { end + 1 }
    }

    pub(crate) open spec fn layout(bytes: Seq<u8>, c: int, a: int, b: int, p: int,
        end: int, dead: bool, digits: Seq<u8>) -> bool
    {
        let len = bytes.len() as int;
        let s = after(a, len);
        let start = after(p, len);
        &&& 0 <= c < len && bytes[c] == 41
        &&& forall|j: int| c < j < len ==> bytes[j] != 41
        &&& field(bytes, c, a)
        &&& field(bytes, s, b)
        &&& field(bytes, after(b, len), p)
        &&& field(bytes, start, end)
        &&& digits == bytes.subrange(start, end)
        &&& dead == (b == s + 1 && (bytes[s] == 90 || bytes[s] == 88 || bytes[s] == 120))
    }

    pub(crate) open spec fn decoded(bytes: Seq<u8>, dead: bool, digits: Seq<u8>) -> bool {
        exists|c: int, a: int, b: int, p: int, end: int|
            #[trigger] layout(bytes, c, a, b, p, end, dead, digits)
    }

    /// State, parent PID and process group follow the closing parenthesis.
    /// A missing group yields an empty span, rejected by the standard i32 parser.
    pub(crate) fn fields<'a>(bytes: &'a [u8]) -> (out: Option<(bool, &'a [u8])>)
        ensures
            out.is_none() ==> forall|i: int| 0 <= i < bytes.len() ==> bytes@[i] != 41,
            out.is_some() ==> decoded(bytes@, out.unwrap().0, out.unwrap().1@),
    {
        let close = match closing(bytes) {
            Some(c) => c,
            None => return None,
        };
        let (_a, state) = split(bytes, close);
        let (b, parent) = split(bytes, state);
        let (_p, group) = split(bytes, parent);
        let (end, _) = split(bytes, group);
        let dead = state < b && b - state == 1
            && (bytes[state] == b'Z' || bytes[state] == b'X' || bytes[state] == b'x');
        let digits = &bytes[group..end];
        assert(layout(bytes@, close as int, _a as int, b as int, _p as int, end as int, dead, digits@));
        assert(decoded(bytes@, dead, digits@));
        Some((dead, digits))
    }

    /// An exited member may still pin the group. Only a timeout here permits
    /// continuing without a confirmed reap. The caller still verifies emptiness.
    pub(crate) fn recheck<D, E, W>(pid: i32, group: i32, observed: Option<i32>, dead: bool,
        deadline: D, hangup: i16, wait: W) -> (out: Result<bool, E>)
        where W: FnOnce(i32, i32, D, i16) -> Result<(), (bool, E)>,
        requires wait.requires((pid, group, deadline, hangup)),
        ensures if observed != Some(group) { out == Ok::<bool, E>(false) }
            else if !dead { out == Ok::<bool, E>(true) }
            else { exists|r: Result<(), (bool, E)>|
                #[trigger] wait.ensures((pid, group, deadline, hangup), r)
                && out == match r {
                    Err((false, e)) => Err(e),
                    _ => Ok(false),
                } },
    {
        if observed != Some(group) { return Ok(false); }
        if live_in_group(observed == Some(group), dead) { return Ok(true); }
        match wait(pid, group, deadline, hangup) {
            Err((timed_out, e)) if !timed_out => Err(e),
            _ => Ok(false),
        }
    }

    /// find_map stops on either a live PID or the first error. Only a missing
    /// stat record may be discarded after a successful membership lookup.
    pub(crate) fn visit<P, E, M, R>(entry: Result<(Option<i32>, P), E>, group: i32,
        member: M, read: R) -> (out: Option<Result<i32, E>>)
        where M: FnOnce(i32, i32) -> Result<bool, E>,
            R: FnOnce(P, i32) -> Result<bool, (bool, E)>,
        requires forall|pid: i32| member.requires((pid, group)),
            forall|p: P, pid: i32| read.requires((p, pid)),
        ensures match entry {
            Err(e) => out == Some(Err::<i32, E>(e)),
            Ok((None, _)) => out.is_none(),
            Ok((Some(pid), p)) => if pid == group { out.is_none() } else {
                exists|lookup: Result<bool, E>| #[trigger] member.ensures((pid, group), lookup)
                    && match lookup {
                        Err(e) => out == Some(Err::<i32, E>(e)),
                        Ok(false) => out.is_none(),
                        Ok(true) => exists|r: Result<bool, (bool, E)>|
                            #[trigger] read.ensures((p, pid), r)
                            && out == match r {
                                Err((false, e)) => Some(Err(e)),
                                Ok(true) => Some(Ok(pid)),
                                _ => None,
                            },
                    }
            },
        },
    {
        let (pid, path) = match entry {
            Err(e) => return Some(Err(e)),
            Ok((None, _)) => return None,
            Ok((Some(pid), path)) => (pid, path),
        };
        if pid == group { return None; }
        match member(pid, group) {
            Err(e) => return Some(Err(e)),
            Ok(false) => return None,
            Ok(true) => (),
        }
        match read(path, pid) {
            Err((missing, e)) => if missing { None } else { Some(Err(e)) },
            Ok(live) => if live { Some(Ok(pid)) } else { None },
        }
    }
    }
}

#[cfg(not(verus_keep_ghost))]
use std::io;
#[cfg(not(verus_keep_ghost))]
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
#[cfg(not(verus_keep_ghost))]
use std::time::Instant;
#[cfg(not(verus_keep_ghost))]
// verus-boundary 04c54d505465bf13bd878a7f93f2a22c6de7568b18b28aa24fd2f6af2ce329e7 Compare an OS monotonic deadline with Instant::now.
fn remaining(deadline: Instant) -> io::Result<std::time::Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "gh process group timed out"))
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 56871bc8af92189609d746e09c0d95cd5c0821b5f8e7e2a5efd1a5185b20af8f Supply the platform exit and inventory callbacks and the original deadline to wait_with.
pub(super) fn wait(pid: u32, deadline: Instant) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    use self::{linux_live_member as live_member, linux_wait_exit as wait_exit};
    #[cfg(target_os = "macos")]
    use self::{macos_live_member as live_member, macos_wait_exit as wait_exit};
    wait_with(pid as libc::pid_t, deadline, wait_exit, |(), group, end| {
        live_member(group, end)
    })
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary b9c6c439f7005ab583cf877c0844b5b1f62d72990c9399dd855a6e95a37d6a84 Decode getpgid and errno for group_membership.
fn belongs_to_group(pid: libc::pid_t, group: libc::pid_t) -> io::Result<bool> {
    let observed = unsafe { libc::getpgid(pid) };
    let error = io::Error::last_os_error();
    group_membership(observed, group, error.raw_os_error() == Some(libc::ESRCH)).ok_or(error)
}

/// Once the leader is reaped, an empty process group is definitive. A still
/// existing group could contain a late fork or have a recycled ID. Preserve
/// the original unknown outcome and never signal that now unpinned identity.
#[cfg(not(verus_keep_ghost))]
// verus-boundary 2d85e87bb6ec74667c0eb0a63bfca091ee94944b7bf4d42c7c718bcbe2acb5bf Pass kill probe and errno to confirmed_absent.
pub(super) fn verify_empty(pid: u32) -> io::Result<()> {
    let group = i32::try_from(pid).map_err(io::Error::other)?;
    let result = unsafe { libc::kill(-group, 0) };
    let error = io::Error::last_os_error();
    if confirmed_absent(result, error.raw_os_error() == Some(libc::ESRCH)) {
        return Ok(());
    }
    if result < 0 {
        return Err(error);
    }
    Err(io::Error::other(
        "cannot confirm that the original gh process group is empty",
    ))
}

#[cfg(all(target_os = "macos", not(verus_keep_ghost)))]
// verus-boundary 222a75f5730118e4052a1da5d8d994478bf8a36bfa521c00935ce8099aa9dbca Provide Darwin list bytes and process observations to list_window, first_member and live_record.
fn macos_live_member(group: libc::pid_t, _deadline: Instant) -> io::Result<Option<libc::pid_t>> {
    // Darwin sys/proc_info.h, omitted by the Rust libc bindings.
    const PROC_PGRP_ONLY: u32 = 2;
    let mut pids = vec![0_i32; 32];
    loop {
        let capacity = i32::try_from(std::mem::size_of_val(&pids[..])).map_err(io::Error::other)?;
        let size = unsafe {
            libc::proc_listpids(
                PROC_PGRP_ONLY,
                group as u32,
                pids.as_mut_ptr().cast(),
                capacity,
            )
        };
        use darwin::List;
        match darwin::list_window(size, capacity) {
            List::Failed => return Err(io::Error::last_os_error()),
            List::Retry => pids.resize(pids.len() * 2, 0),
            List::Records(count) => {
                return darwin::first_member(&pids[..count], group, |pid| {
                    let mut status: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
                    let expected = size_of_val(&status) as i32;
                    // SAFETY: the buffer holds one writable proc_bsdinfo.
                    let bytes = unsafe {
                        libc::proc_pidinfo(
                            pid,
                            libc::PROC_PIDTBSDINFO,
                            0,
                            (&raw mut status).cast(),
                            expected,
                        )
                    };
                    darwin::live_record(
                        bytes,
                        expected,
                        status.pbi_pgid,
                        group as u32,
                        status.pbi_status,
                        libc::SZOMB,
                        libc::ESRCH,
                        || {
                            let error = io::Error::last_os_error();
                            (error.raw_os_error(), error)
                        },
                    )
                });
            }
        }
    }
}

#[cfg(all(target_os = "macos", not(verus_keep_ghost)))]
// verus-boundary 83477e651093c646ba6f37a7ab5c8255a22d1f3831f3792ee4bb1c736f065d6c Supply kqueue registration, group, clock and kevent observations to subscribe, with_subscription and wait_until.
fn macos_wait_exit(pid: libc::pid_t, group: libc::pid_t, deadline: Instant) -> io::Result<()> {
    let raw = unsafe { libc::kqueue() };
    let opened = if raw < 0 {
        Err(io::Error::last_os_error())
    } else {
        // SAFETY: kqueue returned a fresh file descriptor with no other owner.
        Ok(unsafe { OwnedFd::from_raw_fd(raw) })
    };
    let subscription = kqueue::subscribe(opened, pid, |queue, target| {
        let mut event: libc::kevent = unsafe { std::mem::zeroed() };
        event.ident = target as _;
        event.filter = libc::EVFILT_PROC;
        event.flags = libc::EV_ADD | libc::EV_ONESHOT;
        event.fflags = libc::NOTE_EXIT;
        // SAFETY: the queue is open and the change list contains one event.
        let started = unsafe {
            libc::kevent(
                queue.as_raw_fd(),
                &event,
                1,
                std::ptr::null_mut(),
                0,
                std::ptr::null(),
            )
        };
        if started < 0 {
            let error = io::Error::last_os_error();
            Err((error.raw_os_error(), error))
        } else {
            Ok(())
        }
    });
    // Recheck membership after registration in case the PID has been reused.
    with_subscription(
        pid,
        group,
        subscription,
        libc::ESRCH,
        belongs_to_group,
        |queue| {
            kqueue::wait_until(
                deadline,
                io::ErrorKind::TimedOut.into(),
                |end| remaining(end).map(|d| (d.as_secs(), d.subsec_nanos())),
                |seconds, nanos| {
                    let ts = libc::timespec {
                        tv_sec: seconds as _,
                        tv_nsec: nanos as _,
                    };
                    let mut event: libc::kevent = unsafe { std::mem::zeroed() };
                    // SAFETY: the queue is open and event is writable for one result.
                    let n = unsafe {
                        libc::kevent(queue.as_raw_fd(), std::ptr::null(), 0, &mut event, 1, &ts)
                    };
                    if n < 0 {
                        let e = io::Error::last_os_error();
                        Err((e.kind() == io::ErrorKind::Interrupted, e))
                    } else {
                        Ok(n)
                    }
                },
            )
        },
    )
}

#[cfg(all(target_os = "linux", not(verus_keep_ghost)))]
// verus-boundary c918242a706a44e5afe7c77869bf9a323d6cf0b561073e7cac06d9acb81127fe Supply ordered procfs observations, signed integer parsing and pidfd waits to visit, fields and recheck.
fn linux_live_member(group: libc::pid_t, deadline: Instant) -> io::Result<Option<libc::pid_t>> {
    use std::fs;
    fs::read_dir("/proc")?
        .find_map(|entry| {
            let entry = entry.map(|item| {
                let pid = item
                    .file_name()
                    .to_str()
                    .and_then(|s| s.parse::<i32>().ok());
                (pid, item)
            });
            procfs::visit(entry, group, belongs_to_group, |item, pid| {
                let stat = fs::read(item.path().join("stat"))
                    .map_err(|e| (e.kind() == io::ErrorKind::NotFound, e))?;
                let (dead, digits) = procfs::fields(&stat)
                    .ok_or_else(|| (false, io::Error::other("invalid process stat record")))?;
                let observed = std::str::from_utf8(digits)
                    .ok()
                    .and_then(|s| s.parse::<i32>().ok());
                procfs::recheck(
                    pid,
                    group,
                    observed,
                    dead,
                    deadline,
                    libc::POLLHUP,
                    |pid, group, end, event| {
                        wait_pidfd(pid, group, end, event)
                            .map_err(|e| (e.kind() == io::ErrorKind::TimedOut, e))
                    },
                )
                .map_err(|e| (false, e))
            })
        })
        .transpose()
}

#[cfg(all(target_os = "linux", not(verus_keep_ghost)))]
// verus-boundary 312e7401085fa4fe15881145bb017d03b628e8a2562a55fedc4816a2024e0ee8 Subscribe to Linux pidfd process exit.
fn linux_wait_exit(pid: libc::pid_t, group: libc::pid_t, deadline: Instant) -> io::Result<()> {
    wait_pidfd(pid, group, deadline, libc::POLLIN)
}

#[cfg(all(target_os = "linux", not(verus_keep_ghost)))]
// verus-boundary 98791304bd66ebafd5cc2334492fcb74b5f4f85f1ddffbe37a74ded5467a5b6a Supply the Linux pidfd, clock and poll observations to with_subscription and poll_until.
fn wait_pidfd(
    pid: libc::pid_t,
    group: libc::pid_t,
    deadline: Instant,
    event: libc::c_short,
) -> io::Result<()> {
    use pidfd::{PollFailure, poll_until};

    // SAFETY: pidfd_open takes a PID and zero flags and returns a new descriptor on success.
    let raw = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as i32;
    let opened = if raw < 0 {
        let error = io::Error::last_os_error();
        Err((error.raw_os_error(), error))
    } else {
        // SAFETY: the new descriptor has no other owner.
        Ok(unsafe { OwnedFd::from_raw_fd(raw) })
    };
    with_subscription(pid, group, opened, libc::ESRCH, belongs_to_group, |fd| {
        poll_until(
            deadline,
            event,
            libc::POLLHUP,
            libc::EINTR,
            |end| remaining(end).map(|duration| duration.as_millis()),
            |events, millis| {
                let mut ev = libc::pollfd {
                    fd: fd.as_raw_fd(),
                    events,
                    revents: 0,
                };
                // SAFETY: ev is writable for one pollfd and fd is alive throughout the call.
                let count = unsafe { libc::poll(&mut ev, 1, millis) };
                if count < 0 {
                    let error = io::Error::last_os_error();
                    Err((error.raw_os_error(), error))
                } else {
                    Ok((count, ev.revents))
                }
            },
        )
        .map_err(|failure| match failure {
            PollFailure::System(error) => error,
            PollFailure::Timeout => io::ErrorKind::TimedOut.into(),
            PollFailure::Unexpected => io::Error::other("unexpected pidfd event"),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{Instant, io, wait_with};
    use std::cell::RefCell;
    #[test]
    fn procfs_records_preserve_name_bytes_spacing_and_signed_group_ids() {
        use super::procfs::fields;

        for (stat, expected) in [
            (&b"11 (a)\xff b) S 1 7 0"[..], Some((false, Some(7)))),
            (b"11 (a) Z 1 +007", Some((true, Some(7)))),
            (b"11 (a) X 1 -2147483648 0", Some((true, Some(i32::MIN)))),
            (b"11 (a) x 1 -0 0", Some((true, Some(0)))),
            (b"11 (a) XX 1 7 0", Some((false, Some(7)))),
            (b"11 (a)  Z 1 7", Some((false, Some(1)))),
            (b"11 (a) Z 1  7", Some((true, None))),
            (b"11 (a) S 1 2147483648", Some((false, None))),
            (b"11 (a) S 1 \xff", Some((false, None))),
            (b"11 (a) S 1", Some((false, None))),
            (b"11 (a) ", Some((false, None))),
            (b"11 (a S 1 7", None),
        ] {
            let actual = fields(stat).map(|(dead, digits)| {
                let observed = std::str::from_utf8(digits)
                    .ok()
                    .and_then(|s| s.parse::<i32>().ok());
                (dead, observed)
            });
            assert_eq!(actual, expected, "{stat:?}");
        }
    }

    #[test]
    fn procfs_stops_on_the_first_live_member_or_error_after_reaping() {
        use super::procfs::{recheck, visit};

        for (timeout, expected) in [(true, Ok(Some(14))), (false, Err(5))] {
            let mut calls = Vec::new();
            let result = [
                None,
                Some(7),
                Some(10),
                Some(11),
                Some(12),
                Some(13),
                Some(14),
                Some(15),
            ]
            .into_iter()
            .find_map(|pid| {
                visit(
                    Ok((pid, pid)),
                    7,
                    |pid, group| {
                        assert_eq!(group, 7);
                        assert!((10..=14).contains(&pid));
                        Ok(pid != 10)
                    },
                    |path, pid| {
                        assert_eq!(path, Some(pid));
                        calls.push(pid);
                        let (dead, observed) = match pid {
                            11 => return Err((true, 2)),
                            12 => (false, Some(8)),
                            13 => (true, Some(7)),
                            14 => (false, Some(7)),
                            _ => panic!("unexpected stat"),
                        };
                        recheck(pid, 7, observed, dead, 92, 16, |p, g, end, event| {
                            assert_eq!((p, g, end, event), (13, 7, 92, 16));
                            Err((timeout, 5))
                        })
                        .map_err(|e| (false, e))
                    },
                )
            })
            .transpose();
            assert_eq!(result, expected);
            assert_eq!(
                calls,
                if timeout {
                    vec![11, 12, 13, 14]
                } else {
                    vec![11, 12, 13]
                }
            );
        }
    }

    #[test]
    fn darwin_rechecks_full_lists_and_uses_only_returned_records() {
        use super::darwin::{List, first_member, list_window};

        assert_eq!(list_window(-1, 8), List::Failed);
        assert_eq!(list_window(0, 8), List::Failed);
        assert_eq!(list_window(8, 8), List::Retry);
        let pids = [7, 11, 12, 13];
        let List::Records(count) = list_window(12, 16) else {
            panic!("the expanded list is complete");
        };
        assert_eq!(count, 3);
        let selected = first_member(&pids[..count], 7, |pid| match pid {
            11 => Ok::<_, i32>(false),
            12 => Ok(true),
            _ => panic!("queried leader or stale slot"),
        });
        assert_eq!(selected, Ok(Some(12)));
    }

    #[test]
    fn darwin_keeps_record_order_and_stops_on_the_first_error_or_live_pid() {
        use super::darwin::{first_member, live_record};

        for (code, expected, calls) in [
            (Some(libc::ESRCH), Ok(Some(14)), 4),
            (Some(libc::EIO), Err(19), 1),
            (None, Err(19), 1),
        ] {
            let seen = RefCell::new(Vec::new());
            let selected = first_member(&[7, 11, 12, 13, 14, 15], 7, |pid| {
                seen.borrow_mut().push(pid);
                let (bytes, group, state) = match pid {
                    11 => (3, 7, 1),
                    12 => (4, 8, 1),
                    13 => (4, 7, 5),
                    14 => (4, 7, 1),
                    _ => panic!("unexpected lookup {pid}"),
                };
                live_record(bytes, 4, group, 7, state, 5, libc::ESRCH, || {
                    assert_eq!(pid, 11);
                    (code, 19)
                })
            });
            assert_eq!(selected, expected);
            assert_eq!(seen.into_inner(), &[11, 12, 13, 14][..calls]);
        }
        assert_eq!(
            first_member(&[7, 12, 13], 7, |_| Ok::<_, i32>(false)),
            Ok(None)
        );
    }

    #[derive(Debug, PartialEq)]
    enum Event {
        Exit(i32, Result<(), i32>),
        Inventory(Result<Option<i32>, i32>),
    }

    fn replay(events: &[Event], expected: Result<(), i32>) {
        let deadline = Instant::now();
        let script = RefCell::new(events.iter());
        let result = wait_with(
            7,
            deadline,
            |pid, group, end| {
                assert_eq!((group, end), (7, deadline));
                let Some(&Event::Exit(target, reply)) = script.borrow_mut().next() else {
                    panic!("unexpected wait for {pid}");
                };
                assert_eq!(pid, target);
                reply.map_err(io::Error::from_raw_os_error)
            },
            |(), group, end| {
                assert_eq!((group, end), (7, deadline));
                let Some(&Event::Inventory(reply)) = script.borrow_mut().next() else {
                    panic!("unexpected inventory");
                };
                reply.map_err(io::Error::from_raw_os_error)
            },
        );
        assert_eq!(result.map_err(|e| e.raw_os_error().unwrap()), expected);
        assert_eq!(script.into_inner().len(), 0);
    }

    #[test]
    fn refresh_after_each_exit_including_a_reused_pid() {
        use Event::*;
        replay(&[Exit(7, Ok(())), Inventory(Ok(None))], Ok(()));
        replay(
            &[
                Exit(7, Ok(())),
                Inventory(Ok(Some(11))),
                Exit(11, Ok(())),
                Inventory(Ok(Some(11))),
                Exit(11, Ok(())),
                Inventory(Ok(Some(23))),
                Exit(23, Ok(())),
                Inventory(Ok(None)),
            ],
            Ok(()),
        );
    }

    #[test]
    fn first_kernel_error_ends_the_observation() {
        use Event::*;
        replay(&[Exit(7, Err(libc::EPERM))], Err(libc::EPERM));
        replay(
            &[Exit(7, Ok(())), Inventory(Err(libc::EIO))],
            Err(libc::EIO),
        );
        replay(
            &[
                Exit(7, Ok(())),
                Inventory(Ok(Some(11))),
                Exit(11, Err(libc::ETIMEDOUT)),
            ],
            Err(libc::ETIMEDOUT),
        );
        replay(
            &[
                Exit(7, Ok(())),
                Inventory(Ok(Some(11))),
                Exit(11, Ok(())),
                Inventory(Err(libc::EINTR)),
            ],
            Err(libc::EINTR),
        );
    }

    #[test]
    fn kqueue_creation_failure_is_not_a_missing_process() {
        use super::{kqueue::subscribe, with_subscription};
        use std::cell::Cell;

        for (opened, registration, member, expected, calls) in [
            (Err(libc::ESRCH), Ok(()), Ok(true), Err(libc::ESRCH), 0),
            (Ok(42), Err(libc::ESRCH), Ok(true), Ok(()), 1),
            (Ok(42), Err(libc::EINTR), Ok(true), Err(libc::EINTR), 1),
            (Ok(42), Ok(()), Err(libc::EPERM), Err(libc::EPERM), 2),
            (Ok(42), Ok(()), Ok(false), Ok(()), 2),
            (Ok(42), Ok(()), Ok(true), Err(14), 3),
        ] {
            let step = Cell::new(0);
            let armed = subscribe(opened, 11, |fd, pid| {
                assert_eq!((step.replace(1), *fd, pid), (0, 42, 11));
                registration.map_err(|e| (Some(e), e))
            });
            let observed = with_subscription(
                11,
                7,
                armed,
                libc::ESRCH,
                |pid, group| {
                    assert_eq!((step.replace(2), pid, group), (1, 11, 7));
                    member
                },
                |fd| {
                    assert_eq!((step.replace(3), fd), (2, 42));
                    Err(14)
                },
            );
            assert_eq!((observed, step.get()), (expected, calls));
        }
    }

    #[test]
    fn kevent_retries_only_interrupted_waits_with_fresh_timespecs() {
        use super::kqueue::wait_until;
        use std::cell::Cell;

        for (terminal, expected) in [
            (Ok(1), Ok(())),
            (Ok(0), Err(9)),
            (Err((false, 13)), Err(13)),
        ] {
            let step = Cell::new(0);
            let observed = wait_until(
                99,
                9,
                |end| {
                    assert_eq!(end, 99);
                    match step.replace(step.get() + 1) {
                        0 => Ok((2, 73)),
                        2 => Ok((0, 53)),
                        _ => panic!("unexpected clock read"),
                    }
                },
                |seconds, nanos| match step.replace(step.get() + 1) {
                    1 => {
                        assert_eq!((seconds, nanos), (2, 73));
                        Err((true, 4))
                    }
                    3 => {
                        assert_eq!((seconds, nanos), (0, 53));
                        terminal
                    }
                    _ => panic!("unexpected kevent"),
                },
            );
            assert_eq!((observed, step.get()), (expected, 4));
        }

        let step = Cell::new(0);
        let expired = wait_until(
            99,
            9,
            |end| {
                assert_eq!(end, 99);
                match step.replace(step.get() + 1) {
                    0 => Ok((1, 27)),
                    2 => Err(43),
                    _ => panic!("read past the first clock error"),
                }
            },
            |seconds, nanos| {
                assert_eq!((step.replace(2), seconds, nanos), (1, 1, 27));
                Err((true, 4))
            },
        );
        assert_eq!((expired, step.get()), (Err(43), 3));
    }

    #[test]
    fn pidfd_lookup_and_wait_only_run_for_an_open_member() {
        use super::with_subscription;
        use std::cell::Cell;

        for (opened, lookup, expected, calls) in [
            (Err((Some(3), 10)), Ok(true), Ok(()), 0),
            (Err((Some(1), 11)), Ok(true), Err(11), 0),
            (Err((None, 12)), Ok(true), Err(12), 0),
            (Ok(42), Err(13), Err(13), 1),
            (Ok(42), Ok(false), Ok(()), 1),
            (Ok(42), Ok(true), Err(14), 2),
        ] {
            let step = Cell::new(0);
            let observed = with_subscription(
                11,
                7,
                opened,
                3,
                |pid, group| {
                    assert_eq!((step.replace(1), pid, group), (0, 11, 7));
                    lookup
                },
                |fd| {
                    assert_eq!((step.replace(2), fd), (1, 42));
                    Err(14)
                },
            );
            assert_eq!((observed, step.get()), (expected, calls));
        }
    }

    #[test]
    fn interrupted_pidfd_wait_rechecks_the_original_deadline() {
        use super::pidfd::{PollFailure, poll_millis, poll_until};
        use std::cell::Cell;

        assert_eq!(poll_millis(0), 1);
        assert_eq!(poll_millis(2147483645), 2147483646);
        assert_eq!(poll_millis(2147483646), i32::MAX);
        assert_eq!(poll_millis(2147483647), i32::MAX);
        assert_eq!(poll_millis(u128::MAX), i32::MAX);

        for (terminal, expected) in [
            (Ok((1, 16)), Ok(())),
            (Ok((1, 1)), Err(PollFailure::Unexpected)),
            (Ok((1, 8)), Err(PollFailure::Unexpected)),
            (Ok((0, 16)), Err(PollFailure::Timeout)),
            (Err((Some(5), 41)), Err(PollFailure::System(41))),
            (Err((None, 42)), Err(PollFailure::System(42))),
        ] {
            let step = Cell::new(0);
            let result = poll_until(
                99,
                16,
                16,
                4,
                |end| {
                    assert_eq!(end, 99);
                    let index = step.get();
                    step.set(index + 1);
                    match index {
                        0 => Ok(15),
                        2 => Ok(4),
                        4 => Ok(0),
                        _ => panic!("unexpected clock read"),
                    }
                },
                |event, millis| {
                    assert_eq!(event, 16);
                    let index = step.get();
                    step.set(index + 1);
                    match (index, millis) {
                        (1, 16) | (3, 5) => Err((Some(4), 40)),
                        (5, 1) => terminal,
                        _ => panic!("unexpected poll"),
                    }
                },
            );
            assert_eq!((result, step.get()), (expected, 6));
        }
        let hangup = poll_until(
            99,
            1,
            16,
            4,
            |_| Ok::<_, i32>(0),
            |event, millis| {
                assert_eq!((event, millis), (1, 1));
                Ok((1, 16))
            },
        );
        assert_eq!(hangup, Ok(()));

        let step = Cell::new(0);
        let expired = poll_until(
            99,
            1,
            16,
            4,
            |end| {
                assert_eq!(end, 99);
                match step.replace(step.get() + 1) {
                    0 => Ok(2),
                    2 => Err(43),
                    _ => panic!("read the clock after its first error"),
                }
            },
            |event, millis| {
                assert_eq!((event, millis), (1, 3));
                assert_eq!(step.replace(2), 1);
                Err((Some(4), 40))
            },
        );
        assert_eq!((expired, step.get()), (Err(PollFailure::System(43)), 3));
    }
}
