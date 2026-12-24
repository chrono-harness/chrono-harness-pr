//! Select the public check command and the sequence used by the native checks.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Entry { Local, Scratch, Usage }
pub fn public_mode(count: usize, native: bool, linux: bool) -> (out: Entry)
    ensures
        (out is Local) == (count == 0),
        (out is Scratch) == (count == 1 && (native || linux)),
        (out is Usage) == (count > 1 || (count == 1 && !native && !linux)),
{
    if count == 0 { Entry::Local }
    else if count == 1 && (native || linux) { Entry::Scratch } else { Entry::Usage }
}

/// A native worker bypasses public dispatch. The caller supplies exact OS comparisons.
pub(crate) fn route(worker: bool, major: &[u8], count: usize, native: bool, linux: bool)
    -> (out: (bool, Option<Entry>))
    ensures
        out.0 == (major.len() == 1 && major@[0] == 51u8),
        (out.1 is None) == worker,
        !worker ==> (out.1 == Some(Entry::Local)) == (count == 0),
        !worker ==> (out.1 == Some(Entry::Scratch)) == (count == 1 && (native || linux)),
        !worker ==> (out.1 == Some(Entry::Usage)) == (count > 1 || (count == 1 && !native && !linux)),
{
    let legacy = major.len() == 1 && major[0] == b'3';
    if worker { return (legacy, None); }
    (legacy, Some(public_mode(count, native, linux)))
}

/// Do not consult PATH on installer failure, or invoke the checker without PATH.
pub(crate) fn after_install<T, P: FnOnce() -> Option<T>, C: FnOnce(T) -> u8>(
    installed: u8, path: P, check: C,
) -> (result: Result<u8, u8>)
    requires path.requires(()), forall|p: T| check.requires((p,)),
    ensures if installed != 0 { result == Ok::<u8,u8>(installed) }
        else { exists|observed: Option<T>| #[trigger] path.ensures((), observed)
            && match observed {
                None => result == Err::<u8,u8>(1),
                Some(p) => result is Ok && check.ensures((p,), result->Ok_0),
            }
        },
{
    if installed != 0 { return Ok(installed); }
    let Some(p) = path() else { return Err(1); };
    Ok(check(p))
}

pub(crate) fn check_source<T>(value: Option<T>, empty: bool, local: T) -> (source: T)
    ensures source == if value is Some && !empty { value->Some_0 } else { local },
{
    match value { Some(v) if !empty => v, _ => local }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step { Metadata, Graph, Format, Build, Product, Portable, Test, Select, Sources, Linux, Done }

pub fn first(linux: bool) -> (out: Step)
    ensures (out is Linux) == linux, (out is Metadata) == !linux,
{ if linux { Step::Linux } else { Step::Metadata } }

pub fn next(linux: bool, step: Step) -> (out: Step)
    ensures
        match step {
            Step::Metadata => out is Graph, Step::Graph => out is Format,
            Step::Format => out is Build, Step::Build => out is Product,
            Step::Product | Step::Linux => out is Portable,
            Step::Portable => (if linux { out is Done } else { out is Test }),
            Step::Test => out is Select, Step::Select => out is Sources,
            Step::Sources | Step::Done => out is Done,
        },
{
    match step {
        Step::Metadata => Step::Graph, Step::Graph => Step::Format,
        Step::Format => Step::Build, Step::Build => Step::Product,
        Step::Product | Step::Linux => Step::Portable,
        Step::Portable => if linux { Step::Done } else { Step::Test },
        Step::Test => Step::Select, Step::Select => Step::Sources,
        Step::Sources | Step::Done => Step::Done,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Progress { Stop(u8), Advance(Step) }

pub fn after(linux: bool, step: Step, code: u8) -> (out: Progress)
    ensures
        (out is Stop) == (code != 0),
        match out { Progress::Stop(status) => status == code,
            Progress::Advance(s) => match step {
                Step::Metadata => s is Graph, Step::Graph => s is Format,
                Step::Format => s is Build, Step::Build => s is Product,
                Step::Product | Step::Linux => s is Portable,
                Step::Portable => if linux { s is Done } else { s is Test },
                Step::Test => s is Select, Step::Select => s is Sources,
                Step::Sources | Step::Done => s is Done,
            }
        },
{ if code != 0 { Progress::Stop(code) } else { Progress::Advance(next(linux,step)) } }

pub fn exit_status(code: u8, converted: bool) -> (out: u8)
    ensures out == if code != 0 && converted { 1u8 } else { code },
{ if code != 0 && converted { 1 } else { code } }

/// Check scratch first, including when the positional mode is missing.
pub(crate) enum Missing { Scratch, Mode }

pub(crate) fn native_inputs<T>(scratch: Option<T>, linux: Option<bool>)
    -> (out: Result<(T, bool), Missing>)
    ensures out == match scratch {
        None => Err(Missing::Scratch),
        Some(path) => match linux {
            None => Err(Missing::Mode),
            Some(group) => Ok((path, group)),
        },
    },
{
    let Some(path) = scratch else { return Err(Missing::Scratch); };
    let Some(group) = linux else { return Err(Missing::Mode); };
    Ok((path, group))
}

/// Only successful graph and library checks may update the worker.
pub(crate) fn checked_output<T>(code: u8, value: T) -> (out: Result<T, u8>)
    ensures out == if code == 0 { Ok(value) } else { Err(1u8) },
{
    let status = exit_status(code, true);
    if status != 0 { Err(status) } else { Ok(value) }
}


}
