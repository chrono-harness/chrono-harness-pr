//! Offline contract for an independently installed chrono-pr binary.
#![allow(unexpected_cfgs)]

#[cfg(not(verus_keep_ghost))]
use crate::gh_process as process;

#[cfg(verus_keep_ghost)]
use super::super::same_text;
#[cfg(not(verus_keep_ghost))]
use crate::verified_snapshot::same_text;
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
/// Decide which observation prevents the driver from accepting a subprocess result.
#[derive(Debug, PartialEq, Eq)]
pub enum ProcessObservation { Collected, Unfinished, WrongRequestCount, WrongExit, UnexpectedStderr, PrivateOutput }

pub fn local_mock_path(scheme: bool, fragment: bool, authority: bool) -> (valid: bool)
    ensures valid == (!scheme && !fragment && !authority),
{ !(scheme || fragment || authority) }

pub fn historical_coverage(count: usize) -> (complete: bool)
    ensures complete == (count == 50),
{ count == 50 }

pub fn process_observation(completed: bool, calls: usize, requests: usize, observed: Option<u64>, expected: u64,
    empty_stderr: bool, contains_private: bool) -> (result: ProcessObservation)
    ensures result == if !completed { ProcessObservation::Unfinished }
        else if calls != requests { ProcessObservation::WrongRequestCount }
        else if observed != Some(expected) { ProcessObservation::WrongExit }
        else if !empty_stderr { ProcessObservation::UnexpectedStderr }
        else if contains_private { ProcessObservation::PrivateOutput }
        else { ProcessObservation::Collected },
{
    if !completed { ProcessObservation::Unfinished }
    else if calls != requests { ProcessObservation::WrongRequestCount }
    else if !matches!(observed, Some(code) if code == expected) { ProcessObservation::WrongExit }
    else if !empty_stderr { ProcessObservation::UnexpectedStderr }
    else if contains_private { ProcessObservation::PrivateOutput }
    else { ProcessObservation::Collected }
}

/// Additional cases refer to a fixed prefix of the historical request table.
/// Historical cases can only address the request table supplied by the caller.
pub fn fixture_request(index: usize, additional_case: bool, additional_start: usize,
    historical_count: usize, additional_count: usize) -> (source: Option<(bool, usize)>)
    ensures source == (if additional_case && index >= additional_start {
        if (index - additional_start) < additional_count {
            Some((true, (index - additional_start) as usize))
        } else { None }
    } else if index < historical_count { Some((false, index)) } else { None }),
{
    if additional_case && index >= additional_start {
        let offset = index - additional_start;
        if offset < additional_count { Some((true, offset)) } else { None }
    } else if index < historical_count { Some((false, index)) } else { None }
}

pub fn observation_nonce(bytes: &[u8]) -> (valid: bool)
    ensures valid == (bytes.len() == 32 && forall|i: int| 0 <= i < bytes.len()
        ==> (48 <= #[trigger] bytes@[i] <= 57 || 97 <= bytes@[i] <= 102))
{
    if bytes.len() != 32 { return false; }
    let mut i = 0;
    while i < bytes.len()
        invariant i <= bytes.len(), bytes.len() == 32,
            forall|j: int| 0 <= j < i ==> (48 <= #[trigger] bytes@[j] <= 57 || 97 <= bytes@[j] <= 102),
        decreases bytes.len() - i,
    {
        let b = bytes[i];
        if !(48 <= b && b <= 57 || 97 <= b && b <= 102) { return false; }
        i += 1;
    }
    true
}
/// The legacy mock sends a fault on both streams, and invalid JSON only on stdout.
#[derive(Debug, PartialEq, Eq)]
pub enum MockReply { ApiFault, InvalidJson, Body }

pub fn mock_reply(fault: bool, invalid_json: bool) -> (reply: MockReply)
    ensures reply == if fault { MockReply::ApiFault }
        else if invalid_json { MockReply::InvalidJson } else { MockReply::Body },
{
    if fault { MockReply::ApiFault }
    else if invalid_json { MockReply::InvalidJson }
    else { MockReply::Body }
}

/// Python's query has exactly one observation nonce and the requested fields.
pub fn accepts_mock_query(nonce_count: usize, first: &[u8], same_params: bool) -> (accepted: bool)
    ensures accepted == (nonce_count == 1 && same_params && first.len() == 32
        && forall|i: int| 0 <= i < first.len() ==>
            (48 <= #[trigger] first@[i] <= 57 || 97 <= first@[i] <= 102)),
{
    nonce_count == 1 && same_params && observation_nonce(first)
}

/// The parser groups URL-decoded keys. Each group must have exactly one
/// value, including groups whose first value is the one we expected.
pub(crate) fn mock_parameters(expected: usize, groups: &[(usize, bool)]) -> (ok: bool)
    ensures ok == (groups.len() == expected && forall|i:int| 0 <= i < groups.len()
        ==> (#[trigger] groups@[i]) == (1usize, true)),
{
    if groups.len() != expected { return false; }
    let mut i = 0;
    while i < groups.len()
        invariant i <= groups.len(), groups.len() == expected,
            forall|j:int| 0 <= j < i ==> (#[trigger] groups@[j]) == (1usize, true),
        decreases groups.len() - i,
    {
        if groups[i].0 != 1 || !groups[i].1 {
            assert(groups@[i as int] != (1usize, true));
            return false;
        }
        i += 1;
    }
    true
}

pub enum Target { Invalid, Changed, Query }

/// Check the method, headers and local target before consulting the tape.
pub(crate) fn mock_target<E>(get: bool, scheme: bool, fragment: bool, authority: bool,
    same: Result<bool,E>) -> (out: Result<Target,E>)
    ensures out == if !get || scheme || fragment || authority { Ok(Target::Invalid) }
        else { match same {
            Err(e) => Err(e), Ok(true) => Ok(Target::Query), Ok(false) => Ok(Target::Changed),
        } },
{
    if !get || !local_mock_path(scheme, fragment, authority) { return Ok(Target::Invalid); }
    match same { Err(e) => Err(e), Ok(equal) => Ok(if equal { Target::Query } else { Target::Changed }) }
}

pub(crate) fn first_bad_field<F: Fn(usize) -> bool>(count: usize, has_equals: F)
    -> (bad: Option<usize>)
    requires forall|i: usize| i < count ==> has_equals.requires((i,)),
    ensures match bad {
        Some(k) => k < count && has_equals.ensures((k,), false)
            && forall|i: usize| i < k ==> has_equals.ensures((i,), true),
        None => forall|i: usize| i < count ==> has_equals.ensures((i,), true),
    },
{
    let mut i = 0;
    while i < count
        invariant i <= count,
            forall|j: usize| j < count ==> has_equals.requires((j,)),
            forall|j: usize| j < i ==> has_equals.ensures((j,), true),
        decreases count - i,
    {
        let ok = has_equals(i);
        assert(has_equals.ensures((i,), ok));
        if !ok { return Some(i); }
        i += 1;
    }
    None
}

/// Live replay validates the URL first. Readback rejects recorded input
/// first, retaining the entire offending call as its diagnostic.
pub(crate) fn validate_request<T,E,F: FnOnce() -> Result<T,E>, G: FnOnce() -> E>(
    recorded: bool, empty: bool, url: F, input_error: G,
) -> (out: Result<T,E>)
    requires url.requires(()), input_error.requires(()),
    ensures if empty { url.ensures((), out) } else { match out {
        Ok(_) => false,
        Err(e) => if recorded { input_error.ensures((), e) }
            else { url.ensures((), out) ||
                ((exists|v:T| #[trigger] url.ensures((), Ok::<T,E>(v)))
                    && input_error.ensures((), e)) },
    } },
{
    if recorded && !empty { return Err(input_error()); }
    let result = url();
    assert(url.ensures((), result));
    match result {
        Err(e) => Err(e),
        Ok(value) => if empty { Ok(value) } else { Err(input_error()) },
    }
}

pub enum Flag { Null, Boolean(bool), Number(bool), Sized(usize) }

fn fixture_truth(flag: Flag) -> (yes: bool)
    ensures yes == match flag {
        Flag::Null => false, Flag::Boolean(b) => b,
        Flag::Number(zero) => !zero, Flag::Sized(n) => n > 0,
    },
{
    match flag {
        Flag::Null => false,
        Flag::Boolean(b) => b,
        Flag::Number(zero) => !zero,
        Flag::Sized(n) => n != 0,
    }
}

/// Only an absent log starts a new tape. Never rewind after a read error.
pub(crate) fn request_index<E>(log: Result<usize,(bool,E)>) -> (out: Result<usize,E>)
    ensures out == match log {
        Ok(n) => Ok(n), Err((missing,e)) => if missing { Ok(0usize) } else { Err(e) },
    },
{
    match log {
        Ok(count) => Ok(count),
        Err((true,_)) => Ok(0),
        Err((false,error)) => Err(error),
    }
}

/// A failed write or flush cannot become a successful delivery. A failed
/// receipt write takes precedence even when the intended exit was zero.
pub(crate) fn deliver<E, W: FnOnce(MockReply) -> Result<(), E>, R: FnOnce(i32) -> Result<(), E>>(
    fault: bool, invalid: bool, write: W, record: R,
) -> (out: Result<i32,E>)
    requires forall|reply: MockReply| write.requires((reply,)),
        forall|code: i32| record.requires((code,)),
    ensures exists|reply:MockReply, written:Result<(),E>|
        #[trigger] write.ensures((reply,), written)
        && reply == (if fault { MockReply::ApiFault } else if invalid { MockReply::InvalidJson } else { MockReply::Body })
        && match written {
            Err(e) => out == Err(e),
            Ok(_) => exists|code:i32, saved:Result<(),E>| #[trigger] record.ensures((code,), saved)
                && code == (if fault { 1i32 } else { 0i32 })
                && out == match saved { Ok(_) => Ok(code), Err(e) => Err(e) },
        },
{
    let reply = mock_reply(fault, invalid);
    let code = match reply { MockReply::ApiFault => 1, _ => 0 };
    let written = write(reply);
    assert(write.ensures((reply,), written));
    if let Err(e) = written { return Err(e); }
    let saved = record(code);
    assert(record.ensures((code,), saved));
    match saved { Ok(()) => Ok(code), Err(e) => Err(e) }
}

/// Only a typed fixture exception generates a launcher receipt.
pub(crate) fn replay_result<T,E,F: FnOnce(T) -> Result<(), E>>(
    result: Result<i32, Result<T,E>>, save: F,
) -> (out: Result<i32,E>)
    requires forall|v:T| save.requires((v,)),
    ensures match result {
        Ok(code) => out == Ok(code),
        Err(Err(error)) => out == Err(error),
        Err(Ok(v)) => exists|saved: Result<(),E>| #[trigger] save.ensures((v,), saved)
            && out == match saved { Ok(_) => Ok(1i32), Err(e) => Err(e) },
    },
{
    match result {
        Ok(code) => Ok(code),
        Err(Err(error)) => Err(error),
        Err(Ok(v)) => {
            let saved = save(v);
            assert(save.ensures((v,), saved));
            match saved { Ok(()) => Ok(1), Err(e) => Err(e) }
        },
    }
}

pub(crate) fn fixture_enabled<M: FnOnce() -> bool, L: FnOnce() -> bool>(
    gh: bool, marker: M, linked: L,
) -> (yes: bool)
    requires marker.requires(()), linked.requires(()),
    ensures
        yes ==> gh && marker.ensures((), true) && linked.ensures((), true),
        !yes ==> !gh || marker.ensures((), false)
            || (marker.ensures((), true) && linked.ensures((), false)),
{
    gh && marker() && linked()
}

pub(crate) fn fixture_exit<E, F: FnOnce() -> Result<i32,E>>(enabled: bool, consume: F)
    -> (out: Option<(i32,Option<E>)>)
    requires consume.requires(()),
    ensures match out {
        None => !enabled,
        Some((code, None)) => enabled && consume.ensures((), Ok(code)),
        Some((code, Some(e))) => enabled && code == 1 && consume.ensures((), Err(e)),
    },
{
    if !enabled { return None; }
    let result = consume();
    assert(consume.ensures((), result));
    Some(match result { Ok(n) => (n, None), Err(e) => (1, Some(e)) })
}

/// Each UTC timestamp has a whole second or one to nine fractional digits.
pub open spec fn timestamp_byte(i: int, size: int, b: u8) -> bool {
    if i == size - 1 { b == 90 }
    else if i == 4 || i == 7 { b == 45 }
    else if i == 10 { b == 84 }
    else if i == 13 || i == 16 { b == 58 }
    else if i == 19 { b == 46 }
    else { 48 <= b && b <= 57 }
}

pub fn timestamp_shape(bytes: &[u8]) -> (valid: bool)
    ensures valid == ((bytes.len() == 20 || 22 <= bytes.len() <= 30)
        && forall|i: int| 0 <= i < bytes.len() ==> timestamp_byte(i, bytes.len() as int, #[trigger] bytes@[i]))
{
    let size = bytes.len();
    if size != 20 && (size < 22 || size > 30) { return false; }
    let mut i = 0;
    while i < size
        invariant i <= size, size == bytes.len(), 20 <= size <= 30,
            forall|j: int| 0 <= j < i ==> timestamp_byte(j, size as int, #[trigger] bytes@[j]),
        decreases size - i,
    {
        let b = bytes[i];
        let accepted = if i == size - 1 { b == 90u8 }
            else if i == 4 || i == 7 { b == 45u8 }
            else if i == 10 { b == 84u8 }
            else if i == 13 || i == 16 { b == 58u8 }
            else if i == 19 { b == 46u8 }
            else { 48u8 <= b && b <= 57u8 };
        if !accepted { return false; }
        i += 1;
    }
    true
}

pub fn observation_time_field(key: &String) -> (yes: bool)
    ensures yes == (key@ == "started_at"@ || key@ == "completed_at"@
        || key@ == "observed_at"@ || key@ == "validated_at"@)
{
    *key == "started_at".to_string() || *key == "completed_at".to_string() || *key == "observed_at".to_string() || *key == "validated_at".to_string()
}

/// The ordered map retains the last value, but a replacement never
/// moves an existing key or appends a second copy of its name.
fn record_name<'a,T>(names: &mut Vec<&'a str>, key: &'a str, previous: Option<T>)
    ensures final(names)@ == if previous.is_some() { old(names)@ } else { old(names)@.push(key) },
{
    if previous.is_none() { names.push(key); }
}

pub(crate) enum Numeric { Integer, Zero, Decimal }

/// json_syntax supplies a valid number. Only a decimal point or exponent
/// enters the floating formatter. In particular -0.0 keeps its sign.
pub(crate) fn numeric(text: &[u8]) -> (form: Numeric)
    ensures form == if exists|i:int| 0 <= i < text.len() &&
            (#[trigger] text@[i] == 46 || text@[i] == 69 || text@[i] == 101) {
        Numeric::Decimal
    } else if text.len() == 2 && text@[0] == 45 && text@[1] == 48 {
        Numeric::Zero
    } else { Numeric::Integer },
{
    let mut i = 0;
    while i < text.len()
        invariant i <= text.len(), forall|j:int| 0 <= j < i ==>
            (#[trigger] text@[j] != 46 && text@[j] != 69 && text@[j] != 101),
        decreases text.len() - i,
    {
        let b = text[i];
        if b == b'.' || b == b'e' || b == b'E' { return Numeric::Decimal; }
        i += 1;
    }
    if text.len() == 2 && text[0] == b'-' && text[1] == b'0' {
        Numeric::Zero
    } else { Numeric::Integer }
}

/// The ordinary driver embeds the snapshots. Only the launcher requests
/// structured exceptions, and it must also supply a historical file.
pub(crate) enum Driver { Embedded, File, Python }

pub(crate) fn driver(argc: usize, python: bool, historical: bool) -> (out: Option<Driver>)
    ensures out == if argc == 1 { Some(Driver::Embedded) }
        else if argc == 3 && historical { Some(Driver::File) }
        else if argc == 4 && python && historical { Some(Driver::Python) }
        else { None },
{
    match argc {
        1 => Some(Driver::Embedded),
        3 if historical => Some(Driver::File),
        4 if python && historical => Some(Driver::Python),
        _ => None,
    }
}

pub(crate) enum Diagnostic<T> { Plain, Tuple(T), Named(T) }

pub(crate) fn diagnostic<T>(python: bool, typed: Option<T>, assertion: bool, tuple: bool)
    -> (out: Diagnostic<T>)
    ensures out == match typed {
        None => Diagnostic::Plain,
        Some(value) => if !python { Diagnostic::Plain }
            else if assertion && tuple { Diagnostic::Tuple(value) }
            else { Diagnostic::Named(value) },
    },
{
    match typed {
        Some(value) if python => {
            if assertion && tuple { Diagnostic::Tuple(value) } else { Diagnostic::Named(value) }
        }
        _ => Diagnostic::Plain,
    }
}

/// An absent receipt is the empty list. A read or parse error is evidence
/// of failure, even when zero requests were expected.
pub(crate) fn read_lines<T,E,V,F:FnOnce(T) -> Result<Vec<V>,E>>(
    file: Result<T,(bool,E)>, parse: F,
) -> (out: Result<Vec<V>,E>)
    requires forall|text:T| parse.requires((text,)),
    ensures match file {
        Ok(text) => parse.ensures((text,), out),
        Err((absent,error)) => if absent { match out { Ok(lines) => lines.len() == 0, Err(_) => false } }
            else { out == Err(error) },
    },
{
    match file {
        Ok(text) => parse(text),
        Err((true,_)) => Ok(Vec::new()),
        Err((false,e)) => Err(e),
    }
}

/// Read every recorded call in order. A bad request or repeated nonce
/// interrupts readback before the driver's product-exit diagnostic.
pub(crate) enum LogError<E> { Delivery, Invalid(E), Reused(String) }

#[verifier::prophetic]
pub(crate) open spec fn observed<E, F: Fn(usize) -> Result<String,E>>(
    read: F, i: int, nonce: Seq<char>,
) -> bool {
    exists|k:String| #[trigger] read.ensures((i as usize,), Ok::<String,E>(k)) && k@ == nonce
}

#[verifier::prophetic]
pub(crate) open spec fn valid_calls<E, F: Fn(usize) -> Result<String,E>>(
    read: F, prefix: Seq<Seq<char>>,
) -> bool {
    &&& prefix.no_duplicates()
    &&& forall|i:int| 0 <= i < prefix.len() ==> observed(read, i, #[trigger] prefix[i])
}

pub(crate) fn check_log<E, F: Fn(usize) -> Result<String,E>>(
    same_deliveries: bool, count: usize, read: F,
) -> (out: Result<(),LogError<E>>)
    requires forall|i:usize| i < count ==> read.requires((i,)),
    ensures match out {
        Err(LogError::Delivery) => !same_deliveries,
        _ => same_deliveries && exists|p:Seq<Seq<char>>| {
            &&& #[trigger] valid_calls(read, p)
            &&& match out {
                Ok(_) => p.len() == count,
                Err(LogError::Invalid(e)) => p.len() < count
                    && read.ensures((p.len() as usize,), Err(e)),
                Err(LogError::Reused(k)) => p.len() < count && p.contains(k@)
                    && read.ensures((p.len() as usize,), Ok(k)),
                _ => false,
            }
        },
    },
{
    if !same_deliveries { return Err(LogError::Delivery); }
    let mut seen = std::collections::HashSet::<String>::new();
    let ghost mut prefix = Seq::<Seq<char>>::empty();
    proof {
        reveal(vstd::laws_eq::obeys_deep_eq);
        assert(vstd::laws_eq::obeys_deep_eq::<String>());
        prefix.to_set_ensures();
        assert(seen.deep_view() =~= prefix.to_set());
    }
    let mut i = 0;
    while i < count
        invariant i <= count, prefix.len() == i, same_deliveries,
            forall|j:usize| j < count ==> read.requires((j,)),
            vstd::std_specs::hash::hash_set_inv(&seen),
            vstd::laws_eq::obeys_deep_eq::<String>(),
            seen.deep_view() == prefix.to_set(), valid_calls(read, prefix),
        decreases count - i,
    {
        let result = read(i);
        assert(read.ensures((i,), result));
        let key = match result {
            Err(e) => return Err(LogError::Invalid(e)),
            Ok(k) => k,
        };
        let ghost s = key@;
        proof { prefix.to_set_ensures(); }
        if seen.contains(&key) {
            assert(prefix.contains(key@));
            return Err(LogError::Reused(key));
        }
        seen.insert(key);
        proof {
            assert(!prefix.contains(s));
            prefix.lemma_push_to_set_commute(s);
            assert(prefix.push(s).no_duplicates());
            let next = prefix.push(s);
            assert forall|j:int| 0 <= j < next.len() implies observed(read, j, #[trigger] next[j]) by {
                if j == i {
                    assert(read.ensures((j as usize,), Ok(key)));
                    assert(key@ == next[j]);
                } else { assert(next[j] == prefix[j]); assert(observed(read, j, prefix[j])); }
            }
            assert(valid_calls(read, next));
            prefix = next;
        }
        i += 1;
    }
    Ok(())
}

/// Match complete option names. The host splits on punctuation other than
/// hyphen and underscore; the two names may appear in either order.
pub(crate) fn help_word(seen: (bool,bool), word: &str) -> (out: (bool,bool))
    ensures out.0 == (seen.0 || word@ == "--repo"@),
        out.1 == (seen.1 || word@ == "--pr"@),
{
    (seen.0 || same_text(word, "--repo"), seen.1 || same_text(word, "--pr"))
}

pub(crate) enum Case { Historical(bool, bool), Additional }

pub(crate) fn case_kind(index: usize, history: usize, focused: bool) -> (kind: Case)
    ensures kind == if index < history { Case::Historical(index == 16, focused) }
        else { Case::Additional },
{
    if index >= history { Case::Additional }
    else { Case::Historical(index == 16, focused) }
}

/// Callers pass the calendar fields only after the byte shape is known.
/// The time library allows year zero, historical receipts do not.
fn valid_stamp<F:FnOnce() -> Option<i32>>(text: &[u8], calendar: F) -> (yes: bool)
    requires calendar.requires(()),
    ensures yes ==> (text.len() == 20 || 22 <= text.len() <= 30)
        && (forall|i:int| 0 <= i < text.len() ==> timestamp_byte(i, text.len() as int, #[trigger] text@[i]))
        && exists|y:i32| #[trigger] calendar.ensures((), Some(y)) && y >= 1,
        !yes ==> !(text.len() == 20 || 22 <= text.len() <= 30)
            || (exists|i:int| 0 <= i < text.len() && !timestamp_byte(i, text.len() as int, #[trigger] text@[i]))
            || calendar.ensures((), None) || (exists|y:i32| #[trigger] calendar.ensures((), Some(y)) && y < 1),
{
    if !timestamp_shape(text) { return false; }
    let parsed = calendar();
    assert(calendar.ensures((), parsed));
    match parsed { Some(year) => year > 0, None => false }
}

/// Splitlines treats CRLF as a single break and does not add an empty
/// last item after a terminator. Rust enumerates the Unicode scalars.
fn line_break(c: char) -> (yes: bool)
    ensures yes == (c == '\n' || c == '\r' || c == '\u{b}' || c == '\u{c}'
        || c == '\u{1c}' || c == '\u{1d}' || c == '\u{1e}' || c == '\u{85}'
        || c == '\u{2028}' || c == '\u{2029}'),
{
    matches!(c, '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}'
        | '\u{85}' | '\u{2028}' | '\u{2029}')
}

pub(crate) enum Output { Decode, Help, MissingOptions, Failure(ProcessObservation) }

/// Report process errors after the receipt logs, before interpreting stdout.
pub(crate) fn output(verdict: ProcessObservation, help: bool, repo: bool, pr: bool) -> (out: Output)
    ensures out == if verdict != ProcessObservation::Collected { Output::Failure(verdict) }
        else if !help { Output::Decode }
        else if repo && pr { Output::Help }
        else { Output::MissingOptions },
{
    if !matches!(verdict, ProcessObservation::Collected) { Output::Failure(verdict) }
    else if !help { Output::Decode }
    else if !repo || !pr { Output::MissingOptions }
    else { Output::Help }
}

pub(crate) enum Expected<D,B> { Digest(D), Focused(B), Exact }

/// Historical receipts cannot fall back to an example payload.
pub(crate) fn expectation<D,B>(historical: bool, digest: Option<D>, focused: Option<B>)
    -> (mode: Option<Expected<D,B>>)
    ensures mode == match digest {
        Some(d) => Some(Expected::Digest(d)),
        None => if historical { None } else { match focused {
            Some(b) => Some(Expected::Focused(b)), None => Some(Expected::Exact),
        } },
    },
{
    if let Some(d) = digest { return Some(Expected::Digest(d)); }
    if historical { return None; }
    Some(match focused { Some(b) => Expected::Focused(b), None => Expected::Exact })
}

/// A mismatching snapshot must stop before establishing the baseline or
/// printing a PASS. Only historical case 7 supplies the focused reference.
pub(crate) fn complete_case<E, F:FnOnce() -> E>(index: usize, same: bool, mismatch: F)
    -> (out: Result<bool,E>)
    requires mismatch.requires(()),
    ensures match out {
        Ok(remember) => same && remember == (index == 7),
        Err(e) => !same && mismatch.ensures((), e),
    },
{
    if !same { return Err(mismatch()); }
    Ok(index == 7)
}

}

#[cfg(not(verus_keep_ghost))]
mod offline {
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use std::{collections::BTreeMap, error::Error, fmt::Write, fs, path::Path, time::Duration};
    use time::{Date, Month, Time};

    const REPO: &str = "the-omega-institute/trureturing";
    const PRIVATE: &str = "private diagnostics and response body";
    const GET: &[&str] = &[
        "api",
        "--hostname",
        "github.com",
        "--method",
        "GET",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "X-GitHub-Api-Version: 2022-11-28",
        "-H",
        "Cache-Control: no-cache",
    ];

    type Result<T> = std::result::Result<T, Box<dyn Error>>;

    // verus-boundary c1e1bfc6cfc0f772e30bee2848aa49214660f57ef21b18c547cfab56f41847ce Borrow the JSON fixture array.
    fn list(value: &Value) -> Result<&[Value]> {
        value
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| "expected a fixture array".into())
    }

    // The recorded hashes use Python's sorted-key, ASCII JSON with spaced separators.
    // verus-boundary e30dc129dd434f653ac4033b17c4c8ca9087a7db3768cd19065fb2215633ce25 Serialize JSON with the historical escaping convention.
    fn historical_json(value: &Value) -> String {
        match value {
            Value::Object(fields) => {
                let sorted: BTreeMap<_, _> = fields.iter().collect();
                let items: Vec<_> = sorted
                    .into_iter()
                    .map(|(k, v)| format!("{}: {}", historical_json(&json!(k)), historical_json(v)))
                    .collect();
                format!("{{{}}}", items.join(", "))
            }
            Value::Array(items) => format!(
                "[{}]",
                items
                    .iter()
                    .map(historical_json)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Value::String(_) => {
                let mut out = String::new();
                for ch in value.to_string().chars() {
                    if ch < '\u{7f}' {
                        out.push(ch);
                    } else {
                        for unit in ch.encode_utf16(&mut [0; 2]) {
                            write!(&mut out, "\\u{unit:04x}").unwrap();
                        }
                    }
                }
                out
            }
            _ => value.to_string(),
        }
    }

    // verus-boundary 66d0fac6bb6dac008f1608c508f0369cc3ad82a18752487a85c950bd0741eb3c Decode calendar and clock fields with time for valid_stamp.
    fn valid_time(s: &str) -> bool {
        super::valid_stamp(s.as_bytes(), || {
            let number = |start: usize, end: usize| s[start..end].parse::<u8>().ok();
            let year = s[..4].parse().ok()?;
            Date::from_calendar_date(year, Month::try_from(number(5, 7)?).ok()?, number(8, 10)?)
                .ok()?;
            Time::from_hms(number(11, 13)?, number(14, 16)?, number(17, 19)?).ok()?;
            Some(year)
        })
    }

    // verus-boundary 49ea1a6907a02298c0db303e1e86e99031064ec95608d0008843a29611689064 Traverse JSON and normalize observation_time_field values.
    fn normalize(value: &mut Value) -> Result<()> {
        match value {
            Value::Object(fields) => {
                for (key, item) in fields {
                    if super::observation_time_field(key) {
                        if !item.as_str().is_some_and(valid_time) {
                            return Err(
                                format!("invalid observation timestamp {key}: {item}").into()
                            );
                        }
                        *item = json!("<observation-time>");
                    } else {
                        normalize(item)?;
                    }
                }
            }
            Value::Array(items) => items.iter_mut().try_for_each(normalize)?,
            _ => {}
        }
        Ok(())
    }

    // verus-boundary ed8d7d365d139139b99132c1baf874da7c111e634429a5c02817ef0e9b36030c Project filesystem and serde results into read_lines.
    fn lines(path: &Path) -> Result<Vec<Value>> {
        super::read_lines(
            fs::read_to_string(path).map_err(|e| {
                (
                    e.kind() == std::io::ErrorKind::NotFound,
                    Box::<dyn Error>::from(e),
                )
            }),
            |s| {
                s.lines()
                    .map(|line| Ok(serde_json::from_str(line)?))
                    .collect()
            },
        )
    }

    #[derive(Debug)]
    struct FixtureException(Value);

    impl std::fmt::Display for FixtureException {
        // verus-boundary 47a06785b0eb9e565b83268be0d49b1d0fe61ffd80fc854d1b4f8e6825c3262b Display a fixture exception through Rust formatting.
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{}", self.0)
        }
    }

    impl Error for FixtureException {}

    // verus-boundary 2d8ecdb8f706401401ac874ffb6d5a55dda45694a0f57bfe62d60bba308db921 Serialize fixture assertion details.
    fn assertion(detail: Value, tuple: bool) -> Box<dyn Error> {
        Box::new(FixtureException(json!({
            "exception":"AssertionError", "detail":detail, "tuple":tuple
        })))
    }

    // verus-boundary 0d125ec6bae91e81040635de8dc347bcda216bdd5ff82070c68b4c58978f541f Render the requested driver's exception format.
    fn driver_assertion(
        python_errors: bool,
        message: String,
        detail: Value,
        tuple: bool,
    ) -> Box<dyn Error> {
        if python_errors {
            assertion(detail, tuple)
        } else {
            message.into()
        }
    }

    // verus-boundary 8debce6695c76b771a852b44ad0b15bcf389fb488e464eaaaf40496bf06bd8ef Serialize the diagnostic chosen for a named case.
    fn case_error(name: &str, error: Box<dyn Error>, python_errors: bool) -> Box<dyn Error> {
        use super::Diagnostic;
        let ex = error.downcast_ref::<FixtureException>().map(|ex| &ex.0);
        match super::diagnostic(
            python_errors,
            ex,
            ex.is_some_and(|v| v["exception"] == "AssertionError"),
            ex.is_some_and(|v| v["tuple"] == true),
        ) {
            Diagnostic::Plain => format!("{name}: {error}").into(),
            Diagnostic::Tuple(value) => json!({
                "case":name, "exception":"AssertionError", "tuple":value["detail"]
            })
            .to_string()
            .into(),
            Diagnostic::Named(value) => {
                let mut receipt = value.clone();
                receipt["case"] = json!(name);
                receipt.to_string().into()
            }
        }
    }

    // verus-boundary 451be5c4272b7394b49d23b229a501aeba70f0f2307e2b4a7063d12daad41ae0 Borrow a required JSON field or format a fixture error.
    fn required_member<'a>(request: &'a Value, key: &str) -> Result<&'a Value> {
        request.get(key).ok_or_else(|| {
            Box::new(FixtureException(json!({"exception":"KeyError","key":key}))) as Box<dyn Error>
        })
    }

    // verus-boundary baec12daa59d6209eb2d6d6bfdd8f1e1943b51e6e96a336318ff79ca3a331b6b Encode a filesystem exception for the driver.
    fn file_exception(path: &Path, error: std::io::Error) -> Box<dyn Error> {
        Box::new(FixtureException(json!({
            "exception":"OSError","errno":error.raw_os_error(),"path":path
        })))
    }

    // verus-boundary 6239cd8f46cdbfde4650c7700d6d63533fd4e0317e1628b232b303fab99c7334 Parse mock URL fields for local_mock_path and accepts_mock_query.
    fn validate_url(args: &[String], request: &Value) -> Result<String> {
        let Some((url, prefix)) = args.split_last() else {
            return Err(assertion(json!(args), false));
        };
        let url = url
            .trim_start_matches(|c: char| c <= ' ')
            .replace(['\t', '\n', '\r'], "");
        let (url, fragment) = url.split_once('#').unwrap_or((&url, ""));
        let (path, query) = url.split_once('?').unwrap_or((url, ""));
        let scheme = path.split_once(':').is_some_and(|(s, _)| {
            s.starts_with(|c: char| c.is_ascii_alphabetic())
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.'))
        });
        let local = path.strip_prefix("//").unwrap_or(path);
        match super::mock_target(
            prefix == GET,
            scheme,
            !fragment.is_empty(),
            path.strip_prefix("//")
                .is_some_and(|v| !v.is_empty() && !v.starts_with('/')),
            required_member(request, "path").map(|p| p == local),
        )? {
            super::Target::Invalid => return Err(assertion(json!(args), false)),
            super::Target::Changed => return Err(assertion(json!([local, request["path"]]), true)),
            super::Target::Query => {}
        }
        if !query.is_empty() {
            let fields: Vec<_> = query.split('&').collect();
            if let Some(i) = super::first_bad_field(fields.len(), |i| fields[i].contains('=')) {
                let field = fields[i];
                return Err(Box::new(FixtureException(
                    json!({"exception":"ValueError","field":field}),
                )));
            }
        }
        let mut params: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (key, value) in form_urlencoded::parse(query.as_bytes()) {
            params
                .entry(key.into_owned())
                .or_default()
                .push(value.into_owned());
        }
        let nonces = params.remove("_cq_observation").unwrap_or_default();
        let first = nonces.first().map(String::as_str).unwrap_or("");
        let values = required_member(request, "params")?
            .as_object()
            .ok_or("expected query parameter map")?;
        let groups: Vec<_> = params
            .iter()
            .map(|(key, observed)| {
                let expected = values.get(key).and_then(Value::as_str);
                (
                    observed.len(),
                    observed.first().map(String::as_str) == expected,
                )
            })
            .collect();
        let same_params = super::mock_parameters(values.len(), &groups);
        if !super::accepts_mock_query(nonces.len(), first.as_bytes(), same_params) {
            return Err(assertion(json!(args), false));
        }
        Ok(first.to_owned())
    }

    // verus-boundary c0d61a19f1af10047fa580819b2e9540921e9850824eee92ab7fccb37804eadd Project insertion results and valid number lexemes into record_name and numeric, format the ordered fields.
    fn ordered_json(value: &json_syntax::JsonValue) -> String {
        use json_syntax::JsonValue;
        match value {
            JsonValue::Object(entries) => {
                let mut keys = Vec::new();
                let mut values = BTreeMap::new();
                for (key, value) in entries.entries() {
                    let previous = values.insert(key.as_str(), value);
                    super::record_name(&mut keys, key.as_str(), previous);
                }
                let items = keys
                    .iter()
                    .map(|key| {
                        format!(
                            "{}: {}",
                            historical_json(&json!(key)),
                            ordered_json(values[key])
                        )
                    })
                    .collect::<Vec<_>>();
                format!("{{{}}}", items.join(", "))
            }
            JsonValue::Array(items) => format!(
                "[{}]",
                items
                    .iter()
                    .map(ordered_json)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            JsonValue::String(text) => historical_json(&json!(text.as_str())),
            JsonValue::Number(number) => {
                let original = number.to_string();
                match super::numeric(original.as_bytes()) {
                    super::Numeric::Integer => original,
                    super::Numeric::Zero => "0".into(),
                    super::Numeric::Decimal => {
                        let repr = format!("{:?}", original.parse::<f64>().unwrap());
                        if let Some((mantissa, exp)) = repr.split_once('e') {
                            format!("{mantissa}e{:+03}", exp.parse::<i32>().unwrap())
                        } else {
                            repr
                        }
                    }
                }
            }
            JsonValue::Boolean(value) => value.to_string(),
            JsonValue::Null => "null".into(),
        }
    }

    // verus-boundary 9a6e184f5366d01a30e72743249bb13d8efd3986ac31a793ea875cf7b5bb63b9 Decode JSON value kinds using fixture truth semantics.
    fn truthy(value: &Value) -> bool {
        use super::Flag;
        super::fixture_truth(match value {
            Value::Null => Flag::Null,
            Value::Bool(b) => Flag::Boolean(*b),
            Value::Number(n) => Flag::Number(n.as_f64() == Some(0.0)),
            Value::String(s) => Flag::Sized(s.len()),
            Value::Array(items) => Flag::Sized(items.len()),
            Value::Object(fields) => Flag::Sized(fields.len()),
        })
    }

    // verus-boundary ed3379a56636a2dacca2225a0a340def6d044c3919a73a5bafa125f13429d9db Collapse CRLF and count Rust split_terminator records with line_break.
    fn splitline_count(data: &str) -> usize {
        let normalized = data.replace("\r\n", "\n");
        normalized.split_terminator(super::line_break).count()
    }

    // verus-boundary cf288025ccad1546646d95135565cbfc8ee4a0ab701cbee8e85e4817bd3dedc3 Append a fixture observation to the requested file.
    fn append_line(path: &str, line: &str) -> std::io::Result<()> {
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        writeln!(file, "{line}")
    }

    // verus-boundary 4ace139d544d8a9a74f7e62cc5a89cb0576ce019f7034a0bfbb9cf744b1bd664 Write the recorded mock exception or forward the fixture exit.
    pub fn replay_mock(args: &[String], receipt: &Path) -> Result<i32> {
        let result = consume_mock_request(args).map_err(|e| e.downcast::<FixtureException>());
        super::replay_result(result, |detail| {
            fs::write(receipt, serde_json::to_vec(&detail.0)?)?;
            Ok(())
        })
    }

    // verus-boundary 7392d94b1205a0b9ac910f76fd7fa83bd5580ddcd9418e8208f94fe453c664e7 Read the recorded exchange and emit the selected mock_reply.
    pub(super) fn consume_mock_request(args: &[String]) -> Result<i32> {
        use json_syntax::{JsonParse, JsonValue};
        use std::io::{Read, Write};

        let index = super::request_index(
            fs::read_to_string("calls.jsonl")
                .map(|text| splitline_count(&text))
                .map_err(|e| (e.kind() == std::io::ErrorKind::NotFound, e)),
        )?;
        let mut input = String::new();
        std::io::stdin().read_to_string(&mut input)?;
        append_line(
            "calls.jsonl",
            &historical_json(&json!({"args":args,"stdin":input})),
        )?;
        let tape_path = std::env::current_dir()?.join("tape.json");
        let tape = fs::read(&tape_path).map_err(|err| file_exception(&tape_path, err))?;
        let decoded: Value = serde_json::from_slice(&tape).map_err(|_| {
            FixtureException(
                json!({"exception":"JSONDecodeError","document":String::from_utf8_lossy(&tape)}),
            )
        })?;
        let requests = list(&decoded)?;
        let request = requests
            .get(index)
            .ok_or_else(|| assertion(json!(["unexpected request", args]), true))?;
        super::validate_request(
            false,
            input.is_empty(),
            || validate_url(args, request),
            || assertion(json!(input), false),
        )?;
        super::deliver(
            truthy(&request["fault"]),
            truthy(&request["invalid_json"]),
            |reply| {
                // Like the CLI publisher, use File so a bad descriptor is
                // reported before a delivery can be recorded.
                use std::os::fd::AsFd;
                let mut stdout = fs::File::from(std::io::stdout().as_fd().try_clone_to_owned()?);
                match reply {
                    super::MockReply::ApiFault => {
                        writeln!(stdout, "{PRIVATE}")?;
                        let mut stderr =
                            fs::File::from(std::io::stderr().as_fd().try_clone_to_owned()?);
                        writeln!(stderr, "{PRIVATE}")?;
                        stderr.flush()?;
                    }
                    super::MockReply::InvalidJson => {
                        writeln!(stdout, "{PRIVATE}")?;
                    }
                    super::MockReply::Body => {
                        required_member(request, "body")?;
                        let (ordered, _) = JsonValue::parse_slice(&tape)?;
                        let body = ordered
                            .as_array()
                            .and_then(|a| a.get(index))
                            .and_then(JsonValue::as_object)
                            .and_then(|o| {
                                o.entries()
                                    .iter()
                                    .rev()
                                    .find(|(k, _)| k.as_str() == "body")
                                    .map(|(_, v)| v)
                            })
                            .ok_or("missing body")?;
                        writeln!(stdout, "{}", ordered_json(body))?;
                    }
                }
                stdout.flush()?;
                Ok(())
            },
            |exit| {
                append_line(
                    "delivered.jsonl",
                    &format!("{{\"index\": {index}, \"exit\": {exit}}}"),
                )?;
                Ok(())
            },
        )
    }

    // verus-boundary ca8c87d6fb2f34c1bd73b319866873e3c24860db9bf117c5f8eb316e41f0213c Decode stdin and URL fields from recorded command JSON.
    fn validate_call(call: &Value, request: &Value) -> Result<String> {
        let args: Vec<String> = serde_json::from_value(call["args"].clone())?;
        super::validate_request(
            true,
            call["stdin"] == "",
            || validate_url(&args, request),
            || assertion(call.clone(), false),
        )
    }

    // verus-boundary 8793d6c29fc33bd1abba3a4fa07ab61d3b33e9dd877edb3f9404768eecec1caf Project isolated streams, delivery equality and call decoding into process_observation, check_log and output.
    fn run(
        binary: &Path,
        case: &Value,
        tape: &[&Value],
        args: &[String],
        python_errors: bool,
    ) -> Result<Value> {
        let dir = tempfile::Builder::new()
            .prefix("chrono-pr-contract-")
            .tempdir()?;
        if case["missing_gh"] != true {
            fs::write(
                dir.path().join(".chrono-pr-offline-replay"),
                b"chrono-pr/v1",
            )?;
            std::os::unix::fs::symlink(std::env::current_exe()?, dir.path().join("gh"))?;
        }
        fs::write(dir.path().join("tape.json"), serde_json::to_vec(tape)?)?;
        let delivered: Vec<_> = tape.iter().enumerate().map(|(index, request)| {
            json!({"index":index, "exit": i32::from(truthy(&request["fault"]))})
        }).collect();
        let home = dir.path().to_str().ok_or("non-UTF-8 temporary path")?;
        let env = [
            ("PATH", home),
            ("HOME", home),
            ("TMPDIR", home),
            ("LC_ALL", "C"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let mut argv = vec!["contribution-queue".into()];
        argv.extend_from_slice(args);
        let result = super::process::run(
            dir.path(),
            binary,
            &argv,
            &env,
            &[],
            Duration::from_secs(120),
            usize::MAX,
        )?;
        let stdout = std::str::from_utf8(&result.stdout)?
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let stderr = std::str::from_utf8(&result.stderr)?
            .replace("\r\n", "\n")
            .replace('\r', "\n");
        let expected = case["exit"].as_u64().ok_or("missing expected exit code")?;
        let observed = result.exit_code.map(u64::from);
        let calls = if result.failure.is_none() {
            lines(&dir.path().join("calls.jsonl"))?
        } else {
            Vec::new()
        };
        let verdict = super::process_observation(
            result.failure.is_none(),
            calls.len(),
            tape.len(),
            observed,
            expected,
            result.stderr.is_empty(),
            stdout.contains(PRIVATE),
        );
        use super::ProcessObservation::*;
        if verdict == Unfinished {
            return Err(format!(
                "Unfinished: expected exit {expected}, observed {observed:?}, process failure {:?}",
                result.failure
            )
            .into());
        }
        if verdict == WrongRequestCount {
            return Err(driver_assertion(
                python_errors,
                format!(
                    "expected {} requests, observed {}; expected exit {expected}, observed {observed:?}",
                    tape.len(),
                    calls.len()
                ),
                json!([calls.len(), tape.len(), stdout, stderr]),
                true,
            ));
        }

        let deliveries = lines(&dir.path().join("delivered.jsonl"))?;
        use super::{LogError, Output};
        match super::check_log(deliveries == delivered, calls.len(), |i| {
            validate_call(&calls[i], tape[i])
        }) {
            Ok(()) => {}
            Err(LogError::Delivery) => {
                return Err(driver_assertion(
                    python_errors,
                    "request count or delivery log differs from fixture".into(),
                    json!(deliveries),
                    false,
                ));
            }
            Err(LogError::Invalid(error)) => return Err(error),
            Err(LogError::Reused(nonce)) => {
                return Err(driver_assertion(
                    python_errors,
                    "reused nonce".into(),
                    json!(["reused observation nonce", nonce]),
                    true,
                ));
            }
        }
        let help = case["help_output"] == true;
        let (repo, pr) = if help && verdict == Collected {
            stdout
                .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '_')
                .filter(|word| word.starts_with("--"))
                .fold((false, false), super::help_word)
        } else {
            (false, false)
        };
        match super::output(verdict, help, repo, pr) {
            Output::Help => return Ok(Value::Null),
            Output::Decode => {}
            Output::MissingOptions => {
                return Err(driver_assertion(
                    python_errors,
                    "missing --repo or --pr in help output".into(),
                    json!(stdout),
                    false,
                ));
            }
            Output::Failure(verdict) => {
                let exit = result
                    .exit_code
                    .map(i64::from)
                    .or_else(|| result.signal.map(|signal| -i64::from(signal)));
                let (detail, tuple) = match verdict {
                    WrongExit => (json!([exit, expected, stdout, stderr]), true),
                    UnexpectedStderr => (json!(stderr), false),
                    PrivateOutput => (json!(stdout), false),
                    _ => unreachable!(),
                };
                return Err(driver_assertion(
                    python_errors,
                    format!(
                        "{verdict:?}: expected exit {expected}, observed {observed:?}, process failure {:?}",
                        result.failure
                    ),
                    detail,
                    tuple,
                ));
            }
        }
        let mut value = serde_json::from_str(&stdout).map_err(|e| -> Box<dyn Error> {
            if python_errors {
                Box::new(FixtureException(
                    json!({"exception":"JSONDecodeError", "document":stdout}),
                ))
            } else {
                Box::new(e)
            }
        })?;
        normalize(&mut value)?;
        Ok(value)
    }

    // verus-boundary 7aa24a32de2ea1013b3f33241adf3e2829533c133ac4ceccd95d1426593107c8 Decode case_kind, fixture_request and expectation inputs and report complete_case outcomes.
    pub fn check(binary: &Path, fixture: Option<&Path>, python_errors: bool) -> Result<()> {
        let history: Value = match fixture {
            Some(path) => serde_json::from_slice(&fs::read(path)?)?,
            None => serde_json::from_str(include_str!(
                "../tests/contribution_queue_contract/historical.json"
            ))?,
        };
        let extra: Value = serde_json::from_str(include_str!(
            "../tests/contribution_queue_contract/additional.json"
        ))?;
        let historical_requests = list(&history["requests"])?;
        let additional_requests = list(&extra["requests"])?;
        let additional_start = serde_json::from_value(extra["additional_request_start"].clone())?;
        let cases = list(&history["cases"])?;
        if !super::historical_coverage(cases.len()) {
            return Err("all 50 historical snapshots are required".into());
        }
        let mut baseline: Option<Value> = None;
        let mut passed = 0;
        for (i, case) in cases.iter().chain(list(&extra["cases"])?).enumerate() {
            let kind = super::case_kind(i, cases.len(), !case["focused"].is_null());
            let historical_case = matches!(kind, super::Case::Historical(..));
            let expected = super::expectation(
                historical_case,
                case["digest"].as_str(),
                case["focused_base_ref"].as_str(),
            )
            .ok_or("missing historical receipt digest")?;
            let (name, args) = if let super::Case::Historical(label, focused) = kind {
                let suffix = if label {
                    " / test_cli_error_is_versioned_json_and_nonzero"
                } else {
                    ""
                };
                let mut args = vec!["--repo".to_string(), REPO.to_string()];
                if focused {
                    args.extend(["--pr".into(), case["focused"].to_string()]);
                }
                (
                    format!(
                        "{} [{i}]{suffix}",
                        case["name"].as_str().ok_or("missing fixture case name")?
                    ),
                    args,
                )
            } else {
                (
                    case["name"]
                        .as_str()
                        .ok_or("missing fixture case name")?
                        .into(),
                    serde_json::from_value(case["args"].clone())?,
                )
            };
            let tape: Vec<_> = list(&case["requests"])?
                .iter()
                .map(|n| {
                    let index = n
                        .as_u64()
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or("invalid fixture request index")?;
                    match super::fixture_request(
                        index,
                        !historical_case,
                        additional_start,
                        historical_requests.len(),
                        additional_requests.len(),
                    ) {
                        Some((false, n)) => Ok(&historical_requests[n]),
                        Some((true, n)) => Ok(&additional_requests[n]),
                        None => Err("invalid fixture request index"),
                    }
                })
                .collect::<std::result::Result<_, _>>()?;
            let actual = run(binary, case, &tape, &args, python_errors)
                .map_err(|error| case_error(&name, error, python_errors))?;
            let remember = match expected {
                super::Expected::Digest(digest) => {
                    let observed = Sha256::digest(historical_json(&actual))
                        .iter()
                        .map(|byte| format!("{byte:02x}"))
                        .collect::<String>();
                    super::complete_case(i, super::same_text(&observed, digest), || {
                        driver_assertion(
                            python_errors,
                            format!("expected digest {digest}, observed {observed}"),
                            json!([digest, actual]),
                            true,
                        )
                    })
                }
                mode => {
                    let mut focused;
                    let expected = if let super::Expected::Focused(branch) = mode {
                        focused = baseline.clone().ok_or("missing focused baseline")?;
                        focused["prs"]["ready"][0]["base_ref"] = json!(branch);
                        &focused
                    } else {
                        &case["expected"]
                    };
                    super::complete_case(i, &actual == expected, || {
                        driver_assertion(
                            python_errors,
                            format!("expected {expected}, observed {actual}"),
                            json!([expected, actual]),
                            true,
                        )
                    })
                }
            }
            .map_err(|error| case_error(&name, error, python_errors))?;
            if remember {
                baseline = Some(actual);
            }
            println!("PASS {name}");
            passed += 1;
        }
        println!("{passed} chrono-pr contribution queue CLI scenarios passed");
        Ok(())
    }
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 300a14673edb9f85373a3672b548daffeb092653f82f115d0bcbb7a0fa90169b Inspect process arguments for the fixture invocation.
fn is_fixture(program: &std::ffi::OsStr) -> bool {
    let program = std::path::Path::new(program);
    fixture_enabled(
        program.file_name() == Some("gh".as_ref()),
        || std::fs::read(".chrono-pr-offline-replay").is_ok_and(|s| s == b"chrono-pr/v1"),
        || {
            std::fs::read_link("gh")
                .and_then(std::fs::canonicalize)
                .ok()
                .zip(std::env::current_exe().and_then(std::fs::canonicalize).ok())
                .is_some_and(|(link, exe)| link == exe)
        },
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 2207c0ffffab937a5033af474601bffa9d0606aef861a248a8a90d4e10a5abc2 Dispatch the fixture process and report its diagnostics.
pub fn dispatch_fixture(program: &std::ffi::OsStr) {
    if let Some((exit, diagnostic)) = fixture_exit(is_fixture(program), || {
        let args: Vec<String> = std::env::args().skip(1).collect();
        offline::consume_mock_request(&args)
    }) {
        if let Some(error) = diagnostic {
            eprintln!("{error}");
        }
        std::process::exit(exit);
    }
}

/// Run the offline suite against the binary selected by the caller.
#[cfg(not(verus_keep_ghost))]
// verus-boundary 9a2d5d04c218862286ffeeaced1d661af009462fa291fd16cac5eb4773c35d0f Map driver mode to OS paths and open the selected product.
pub fn verify(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let python = args.first().is_some_and(|arg| arg == "--python-errors");
    let historical = args
        .get(args.len().saturating_sub(3))
        .is_some_and(|arg| arg == "--historical");
    let (binary, fixture, python_errors) = match driver(args.len(), python, historical) {
        Some(Driver::Embedded) => (&args[0], None, false),
        Some(Driver::File) => (&args[2], Some(std::path::Path::new(&args[1])), false),
        Some(Driver::Python) => (&args[3], Some(std::path::Path::new(&args[2])), true),
        None => return Err("expected one chrono-pr path".into()),
    };
    offline::check(&std::fs::canonicalize(binary)?, fixture, python_errors)
}

#[cfg(not(verus_keep_ghost))]
pub use offline::replay_mock;
