//! Schedule a read of the original PR under the caller's monotonic deadline.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
pub fn valid_watch_interval(seconds: u64) -> (valid: bool)
    ensures valid == (60 <= seconds <= 3600),
{
    seconds >= 60 && seconds <= 3600
}

/// A full interval must fit strictly inside the budget to allow another read.
/// At the deadline, wait out only the remainder and retain the last observation.
pub fn watch_delay(seconds: u64, remaining_ns: Option<u128>) -> (plan: (u64, bool))
    requires 60 <= seconds <= 3600,
    ensures
        plan.1 == (remaining_ns.is_none() || remaining_ns.unwrap() > seconds as int * 1_000_000_000),
        plan.1 ==> plan.0 == seconds as int * 1_000_000_000,
        !plan.1 ==> remaining_ns.is_some() && plan.0 == remaining_ns.unwrap(),
{
    let interval = seconds * 1_000_000_000;
    match remaining_ns {
        Some(ns) if ns <= interval as u128 => (ns as u64, false),
        _ => (interval, true),
    }
}
}
