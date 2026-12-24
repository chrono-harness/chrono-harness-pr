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
        exists|pid: i32, waited: Result<S, E>|
            #[trigger] wait_exit.ensures((pid, group, deadline), waited)
            && pid == member.unwrap_or(group)
            && match waited {
                Err(e) => out == Err::<Option<i32>, E>(e),
                Ok(exit) => inventory.ensures((exit, group, deadline), out),
            },
{
    let pid = member.unwrap_or(group);
    let waited = wait_exit(pid, group, deadline);
    assert(wait_exit.ensures((pid, group, deadline), waited));
    match waited {
        Err(error) => Err(error),
        Ok(exit) => inventory(exit, group, deadline),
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
// verus-boundary ac969c7af62a45dcf012827916c60cfbc6693e5803ddc51d5335060e84b12397 Supply the platform exit and inventory callbacks and the original deadline to wait_with.
pub(super) fn wait(pid: u32, deadline: Instant) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    use self::{linux_live_member as live_member, linux_wait_exit as wait_exit};
    #[cfg(target_os = "macos")]
    use self::{macos_live_member as live_member, macos_wait_exit as wait_exit};
    wait_with(pid as libc::pid_t, deadline, wait_exit, live_member)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 0dfeafad93211dcec9c18eb3bb7c504ac1885e971b5387f9cfb8d6d69b07e3f9 Repeat wait_round on the same deadline until the inventory has no live member or an observation fails.
fn wait_with(
    group: i32,
    deadline: Instant,
    mut wait_exit: impl FnMut(i32, i32, Instant) -> io::Result<()>,
    mut inventory: impl FnMut(i32, Instant) -> io::Result<Option<i32>>,
) -> io::Result<()> {
    let mut member = None;
    loop {
        member = wait_round(group, member, deadline, &mut wait_exit, |(), group, end| {
            inventory(group, end)
        })?;
        if member.is_none() {
            return Ok(());
        }
    }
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
// verus-boundary d5b1203bdc9079e6f71c0f42160854eaeceae43e6427ff16c8981a52990fa9b0 Read Darwin proc records for live_in_group.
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
        if size <= 0 {
            return Err(io::Error::last_os_error());
        }
        if size == capacity {
            pids.resize(pids.len() * 2, 0);
            continue;
        }
        for &pid in &pids[..size as usize / size_of::<i32>()] {
            if pid == group {
                continue;
            }
            let mut status: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
            let bytes = unsafe {
                libc::proc_pidinfo(
                    pid,
                    libc::PROC_PIDTBSDINFO,
                    0,
                    (&raw mut status).cast(),
                    size_of_val(&status) as i32,
                )
            };
            if bytes != size_of_val(&status) as i32 {
                let error = io::Error::last_os_error();
                if error.raw_os_error() == Some(libc::ESRCH) {
                    continue;
                }
                return Err(error);
            }
            if live_in_group(
                status.pbi_pgid == group as u32,
                status.pbi_status == libc::SZOMB,
            ) {
                return Ok(Some(pid));
            }
        }
        return Ok(None);
    }
}

#[cfg(all(target_os = "macos", not(verus_keep_ghost)))]
// verus-boundary dbeacfdaa3e3e27cdd01941bf92d87dc7a8913e28bcbbcaf551a64635faa1e82 Register a kqueue exit event and wait against the OS deadline.
fn macos_wait_exit(pid: libc::pid_t, group: libc::pid_t, deadline: Instant) -> io::Result<()> {
    let raw = unsafe { libc::kqueue() };
    if raw < 0 {
        return Err(io::Error::last_os_error());
    }
    let queue = unsafe { OwnedFd::from_raw_fd(raw) };
    let mut event: libc::kevent = unsafe { std::mem::zeroed() };
    event.ident = pid as _;
    event.filter = libc::EVFILT_PROC;
    event.flags = libc::EV_ADD | libc::EV_ONESHOT;
    event.fflags = libc::NOTE_EXIT;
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
        return if error.raw_os_error() == Some(libc::ESRCH) {
            Ok(())
        } else {
            Err(error)
        };
    }
    // If the original member disappeared during registration, the new process
    // with this PID is outside our group. Never wait on an unrelated one.
    if !belongs_to_group(pid, group)? {
        return Ok(());
    }
    loop {
        let timeout = remaining(deadline)?;
        let ts = libc::timespec {
            tv_sec: timeout.as_secs() as _,
            tv_nsec: timeout.subsec_nanos() as _,
        };
        let n = unsafe { libc::kevent(queue.as_raw_fd(), std::ptr::null(), 0, &mut event, 1, &ts) };
        if n > 0 {
            return Ok(());
        }
        if n == 0 {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

#[cfg(all(target_os = "linux", not(verus_keep_ghost)))]
// verus-boundary de2911935432c8ae84b6cd6a96478a316085f749dc7e62f9d3f6f9532dcc8f02 Decode procfs process records for live_in_group.
fn linux_live_member(group: libc::pid_t, deadline: Instant) -> io::Result<Option<libc::pid_t>> {
    use std::fs;
    for entry in fs::read_dir("/proc")? {
        let entry = entry?;
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<i32>().ok())
        else {
            continue;
        };
        if pid == group || !belongs_to_group(pid, group)? {
            continue;
        }
        let stat = match fs::read(entry.path().join("stat")) {
            Ok(stat) => stat,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        // comm may contain parentheses, spaces and non-UTF-8 bytes. The
        // following state and pgrp fields are defined as ASCII by proc_pid_stat.
        let close = stat
            .iter()
            .rposition(|b| *b == b')')
            .ok_or_else(|| io::Error::other("invalid process stat record"))?;
        let fields = &stat[close..];
        let mut fields = fields.split(|b| *b == b' ').skip(1);
        let state = fields.next();
        let current_group = fields
            .nth(1)
            .and_then(|s| std::str::from_utf8(s).ok())
            .and_then(|s| s.parse::<i32>().ok());
        if current_group != Some(group) {
            continue;
        }
        if live_in_group(
            current_group == Some(group),
            matches!(state, Some(b"Z" | b"X" | b"x")),
        ) {
            return Ok(Some(pid));
        }
        // An exited member keeps its group alive until its parent reaps it.
        // The leader still pins the group here. Wait for the kernel's reaping
        // event within the original deadline, then apply the final group check.
        match wait_pidfd(pid, group, deadline, libc::POLLHUP) {
            Err(error) if error.kind() == io::ErrorKind::TimedOut => {}
            result => result?,
        }
    }
    Ok(None)
}

#[cfg(all(target_os = "linux", not(verus_keep_ghost)))]
// verus-boundary 312e7401085fa4fe15881145bb017d03b628e8a2562a55fedc4816a2024e0ee8 Subscribe to Linux pidfd process exit.
fn linux_wait_exit(pid: libc::pid_t, group: libc::pid_t, deadline: Instant) -> io::Result<()> {
    wait_pidfd(pid, group, deadline, libc::POLLIN)
}

#[cfg(all(target_os = "linux", not(verus_keep_ghost)))]
// verus-boundary 038d131d6eb2089ce7b282c4ee2237152a44174a259e79e86fd543278530e683 Poll the kernel descriptor and apply observed_pidfd_event.
fn wait_pidfd(
    pid: libc::pid_t,
    group: libc::pid_t,
    deadline: Instant,
    event: libc::c_short,
) -> io::Result<()> {
    let raw = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as i32;
    if raw < 0 {
        let error = io::Error::last_os_error();
        return if error.raw_os_error() == Some(libc::ESRCH) {
            Ok(())
        } else {
            Err(error)
        };
    }
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    if !belongs_to_group(pid, group)? {
        return Ok(());
    }
    let mut ev = libc::pollfd {
        fd: fd.as_raw_fd(),
        events: event,
        revents: 0,
    };
    loop {
        let timeout = remaining(deadline)?;
        let millis = i32::try_from(timeout.as_millis().saturating_add(1)).unwrap_or(i32::MAX);
        let n = unsafe { libc::poll(&mut ev, 1, millis) };
        if observed_pidfd_event(n, ev.revents, event, libc::POLLHUP) {
            return Ok(());
        }
        if n > 0 {
            return Err(io::Error::other("unexpected pidfd event"));
        }
        if n == 0 {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Instant, io, wait_with};
    use std::cell::RefCell;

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
            |group, end| {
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
}
