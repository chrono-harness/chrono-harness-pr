#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {

fn equal(left: &str, right: &str) -> (same: bool)
    ensures same == (left@ == right@),
{ left.to_string() == right.to_string() }

/// Each export wraps and adds its function in one PyO3 call boundary.
pub(super) fn register<E, V, R>(verify: V, run: R) -> (out: Result<(), E>)
    where V: FnOnce() -> Result<(), E>, R: FnOnce() -> Result<(), E>,
    requires verify.requires(()), run.requires(()),
    ensures exists|first: Result<(), E>| #[trigger] verify.ensures((), first)
        && match first {
            Err(e) => out == Err::<(), E>(e),
            Ok(()) => run.ensures((), out),
        },
{
    let first = verify();
    assert(verify.ensures((), first));
    match first { Err(e) => Err(e), Ok(()) => run() }
}

/// Check the product identity before consulting the launcher. A failure at
/// any stage remains the result even when a later operation would fail too.
pub(super) fn recipe<T, W, E, I, B, X, C>(
    identity: I, build: B, executable: X, workflow: C,
) -> (out: Result<W, E>)
    where I: Fn(&'static str, &'static str) -> Result<(), E>,
        B: FnOnce() -> Result<T, E>, X: FnOnce(T) -> Result<(), E>,
        C: FnOnce() -> Result<W, E>,
    requires identity.requires(("kind", "binary")),
        identity.requires(("binary", "chrono-pr")),
        build.requires(()),
        forall|file: T| executable.requires((file,)),
        workflow.requires(()),
    ensures exists|kind: Result<(), E>| #[trigger] identity.ensures(("kind", "binary"), kind)
        && match kind {
            Err(e) => out == Err::<W, E>(e),
            Ok(()) => exists|name: Result<(), E>|
                #[trigger] identity.ensures(("binary", "chrono-pr"), name) && match name {
                Err(e) => out == Err::<W, E>(e),
                Ok(()) => exists|launch: Result<T, E>| #[trigger] build.ensures((), launch)
                    && match launch {
                        Err(e) => out == Err::<W, E>(e),
                        Ok(file) => exists|access: Result<(), E>|
                            #[trigger] executable.ensures((file,), access) && match access {
                                Err(e) => out == Err::<W, E>(e),
                                Ok(()) => workflow.ensures((), out),
                            },
                    },
            },
        },
{
    let kind = identity("kind", "binary");
    assert(identity.ensures(("kind", "binary"), kind));
    if let Err(e) = kind { return Err(e); }
    let name = identity("binary", "chrono-pr");
    assert(identity.ensures(("binary", "chrono-pr"), name));
    if let Err(e) = name { return Err(e); }
    let launch = build();
    assert(build.ensures((), launch));
    let file = match launch { Ok(file) => file, Err(e) => return Err(e) };
    let access = executable(file);
    assert(executable.ensures((file,), access));
    match access { Err(e) => Err(e), Ok(()) => workflow() }
}

/// Only a build dictionary authorizes the fixed launcher, after a manifest check.
pub(super) fn launcher<T, E, M, P, S>(dictionary: bool, manifest: M, path: P, string: S)
    -> (out: Result<T, E>)
    where M: FnOnce() -> Result<(), E>, P: FnOnce(&'static str) -> T,
        S: FnOnce() -> Result<T, E>,
    requires dictionary ==> manifest.requires(()),
        dictionary ==> path.requires((".chrono-harness/build-release.sh",)),
        !dictionary ==> string.requires(()),
    ensures if dictionary {
        exists|check: Result<(), E>| #[trigger] manifest.ensures((), check) && match check {
            Err(e) => out == Err::<T, E>(e),
            Ok(()) => out matches Ok(file) && path.ensures((".chrono-harness/build-release.sh",), file),
        }
    } else { string.ensures((), out) },
{
    if !dictionary { return string(); }
    let check = manifest();
    assert(manifest.ensures((), check));
    match check {
        Err(e) => Err(e),
        Ok(()) => Ok(path(".chrono-harness/build-release.sh")),
    }
}

/// Both host functions receive the same pair of command and judge adapters.
pub(super) fn release_call<C, J, F, P, U>(plan: bool, commands: C, judge: J, select: P, publish: U)
    -> (out: Result<(), F>)
    where P: FnOnce(C, J) -> Result<(), F>, U: FnOnce(C, J) -> Result<(), F>,
    requires if plan { select.requires((commands, judge)) } else { publish.requires((commands, judge)) },
    ensures if plan { select.ensures((commands, judge), out) } else { publish.ensures((commands, judge), out) },
{
    if plan { select(commands, judge) } else { publish(commands, judge) }
}

/// Keep the host's public exit code unless reporting the original failure fails.
pub(super) fn release_status<F, E, S, D>(result: Result<(), F>, public: S, report: D)
    -> (out: Result<i32, E>)
    where S: FnOnce(bool) -> i32, D: FnOnce(F) -> Result<(), E>,
    requires public.requires((result.is_ok(),)),
        forall|f: F| report.requires((f,)),
    ensures exists|status: i32| #[trigger] public.ensures((result.is_ok(),), status)
        && match result {
            Ok(()) => out == Ok::<i32, E>(status),
            Err(f) => exists|shown: Result<(), E>| #[trigger] report.ensures((f,), shown)
                && out == match shown { Ok(()) => Ok(status), Err(e) => Err(e) },
        },
{
    let status = public(result.is_ok());
    assert(public.ensures((result.is_ok(),), status));
    if let Err(f) = result {
        let shown = report(f);
        assert(report.ensures((f,), shown));
        if let Err(e) = shown { return Err(e); }
    }
    Ok(status)
}

/// A judge exception wins even when it has no additional site. A failed
/// traceback assignment prevents display from replacing the Python error.
pub(super) fn with_trace<T, E, A, D>(judge: Option<T>, transport: Option<T>, attach: A, display: D)
    -> (out: Result<(), E>)
    where A: FnOnce(&T) -> Result<(), E>, D: FnOnce(Option<T>) -> Result<(), E>,
    requires forall|t: &T| attach.requires((t,)),
        forall|t: Option<T>| display.requires((t,)),
    ensures if judge.is_none() && transport.is_none() {
        display.ensures((None::<T>,), out)
    } else {
        exists|t: T, set: Result<(), E>| #[trigger] attach.ensures((&t,), set)
            && Some(t) == (if judge.is_some() { judge } else { transport })
            && match set {
                Err(e) => out == Err::<(), E>(e),
                Ok(()) => display.ensures((Some(t),), out),
            }
    },
{
    let cause = match judge { Some(t) => Some(t), None => transport };
    if let Some(t) = &cause {
        let set = attach(t);
        assert(attach.ensures((t,), set));
        if let Err(e) = set { return Err(e); }
    }
    display(cause)
}

pub(super) open spec fn without_tail<'a>(frames: Seq<&'a str>, tail: &str) -> Seq<&'a str> {
    if frames.len() > 0 && frames.last()@ == tail@ { frames.drop_last() } else { frames }
}

fn remove_tail<'a>(frames: &mut Vec<&'a str>, tail: &str)
    ensures final(frames)@ == without_tail(old(frames)@, tail),
{
    if frames.len() > 0 && equal(frames[frames.len() - 1], tail) {
        frames.pop();
    }
}

/// Trim at most one of each final frame, in order, before appending the new site.
pub(super) fn trace_sites<'a>(mut frames: Vec<&'a str>, site: Option<&'a str>)
    -> (out: Vec<&'a str>)
    ensures ({
        let base = without_tail(frames@, "judge.raise");
        out@ == match site {
            None => base,
            Some(s) => if s@ == "route.output"@ {
                without_tail(base, "route.judge").push(s)
            } else { base.push(s) },
        }
    }),
{
    remove_tail(&mut frames, "judge.raise");
    if let Some(s) = site {
        if equal(s, "route.output") { remove_tail(&mut frames, "route.judge"); }
        frames.push(s);
    }
    frames
}

pub fn publication_http(args: &[String]) -> (http: bool)
    ensures http == (args.len() >= 5 && args@[0]@ == "api"@
        && args@[1]@ == "--method"@ && args@[4]@ == "--include"@),
{
    args.len() >= 5 && equal(args[0].as_str(), "api")
        && equal(args[1].as_str(), "--method") && equal(args[4].as_str(), "--include")
}

pub(super) open spec fn api(args: &[String]) -> bool {
    args.len() > 0 && args@[0]@ == "api"@
}

pub(super) open spec fn with_status(args: &[String]) -> bool {
    exists|i: int| 0 <= i < args.len() && (#[trigger] args@[i])@ == "--include"@
}

fn plain_api(args: &[String]) -> (plain: bool)
    ensures plain == (api(args) && !with_status(args)),
{
    if args.len() == 0 || !equal(args[0].as_str(), "api") { return false; }
    let marker = "--include".to_string();
    let mut i = 1;
    while i < args.len()
        invariant
            1 <= i <= args.len(),
            marker@ == "--include"@,
            forall|j: int| 0 <= j < i ==> (#[trigger] args@[j])@ != "--include"@,
        decreases args.len() - i,
    {
        let arg = &args[i];
        if *arg == marker { return false; }
        i += 1;
    }
    true
}

/// Preserve the subprocess argv even for incomplete or nonstandard API calls.
/// Only the exact HTTP layout passes a method and endpoint to urllib.
pub(super) fn dispatch<'a, T, E, H, G>(
    program: &'a str, args: &'a [String], http: H, run: G,
) -> (out: Result<T, E>)
    where H: FnOnce(&'a String, &'a String) -> Result<T, E>,
          G: FnOnce(&'a str, &'a [String], bool) -> Result<T, E>,
    requires forall|m: &'a String, p: &'a String| http.requires((m, p)),
        run.requires((program, args, api(args))),
    ensures if args.len() >= 5 && api(args) && args@[1]@ == "--method"@
        && args@[4]@ == "--include"@ {
        http.ensures((&args[2], &args[3]), out)
    } else {
        run.ensures((program, args, api(args)), out)
    },
{
    if publication_http(args) {
        http(&args[2], &args[3])
    } else {
        let capture = args.len() > 0 && equal(args[0].as_str(), "api");
        run(program, args, capture)
    }
}

/// errno is optional metadata on the original exception, never a new failure.
pub(super) fn transport_reply<T, E, N, S, F>(
    args: &[String], result: Result<T, E>, errno: N, system: S, message: F,
) -> (out: Result<T, String>)
    where N: FnOnce(&E) -> Option<i32>, S: FnOnce(i32) -> String, F: FnOnce(E) -> String,
    requires forall|e: &E| errno.requires((e,)),
        forall|code: i32| system.requires((code,)),
        forall|e: E| message.requires((e,)),
    ensures match result {
        Ok(reply) => out == Ok::<T, String>(reply),
        Err(e) => out matches Err(text) && (if api(args) && !with_status(args) {
            exists|n: Option<i32>| #[trigger] errno.ensures((&e,), n) && match n {
                Some(code) => exists|reason: String| #[trigger] system.ensures((code,), reason)
                    && text@ == "E_RELEASE_PUBLICATION: "@ + reason@,
                None => message.ensures((e,), text),
            }
        } else { message.ensures((e,), text) }),
    },
{
    let e = match result { Ok(reply) => return Ok(reply), Err(e) => e };
    if plain_api(args) {
        let number = errno(&e);
        assert(errno.ensures((&e,), number));
        if let Some(code) = number {
            let reason = system(code);
            assert(system.ensures((code,), reason));
            let mut text = "E_RELEASE_PUBLICATION: ".to_string();
            text.push_str(reason.as_str());
            return Err(text);
        }
    }
    Err(message(e))
}

/// A context manager receives the load exception. If exit itself fails, it
/// takes precedence and the original exception is not retained.
pub(super) fn close_response<T, E, C, R>(
    read: Result<T, E>, close: C, retain: R,
) -> (out: Result<T, E>)
    where C: FnOnce(Option<&E>) -> Result<(), E>, R: FnOnce(&E, &'static str),
    requires forall|e: Option<&E>| close.requires((e,)),
        forall|e: &E| retain.requires((e, "request.json")),
    ensures exists|original: Option<&E>, done: Result<(), E>|
        #[trigger] close.ensures((original,), done)
        && original == (match read { Ok(_) => None::<&E>, Err(e) => Some(&e) }) && match done {
        Err(e) => out == Err::<T, E>(e),
        Ok(()) => match read {
            Ok(t) => out == Ok::<T, E>(t),
            Err(e) => out == Err::<T, E>(e) && retain.ensures((&e, "request.json"), ()),
        }
    },
{
    let original = match &read { Ok(_) => None, Err(e) => Some(e) };
    let done = close(original);
    assert(close.ensures((original,), done));
    if let Err(e) = done { return Err(e); }
    match read {
        Ok(t) => Ok(t),
        Err(e) => { retain(&e, "request.json"); Err(e) },
    }
}

/// Only HTTPError carries a status line. Other exceptions retain their original site.
pub(super) fn open_error<T, E, H, R>(e: E, http: bool, status: H, retain: R)
    -> (out: Result<T, E>)
    where H: FnOnce(E) -> Result<T, E>, R: FnOnce(&E, &'static str),
    requires http ==> status.requires((e,)),
        !http ==> retain.requires((&e, "request.open")),
    ensures if http { status.ensures((e,), out) }
        else { out == Err::<T, E>(e) && retain.ensures((&e, "request.open"), ()) },
{
    if http { status(e) } else { retain(&e, "request.open"); Err(e) }
}

/// The caller supplies JSON equality and both concrete encoders.
pub(super) fn body_bytes<T, E, L, J>(undraft: bool, literal: L, encode: J)
    -> (out: Result<T, E>)
    where L: FnOnce(&'static str) -> T, J: FnOnce() -> Result<T, E>,
    requires undraft ==> literal.requires(("{\"draft\":false}",)),
        !undraft ==> encode.requires(()),
    ensures if undraft { out matches Ok(bytes) && literal.ensures(("{\"draft\":false}",), bytes) }
        else { encode.ensures((), out) },
{
    if undraft { Ok(literal("{\"draft\":false}")) } else { encode() }
}

/// A returncode lookup failure prevents reading stdout. A nonzero code is
/// still a reply, with the original bytes if the command captured them.
pub(super) fn child_reply<E, R>(status: Result<i32, E>, capture: bool, read: R)
    -> (out: Result<(i32, Vec<u8>), E>)
    where R: FnOnce() -> Result<Vec<u8>, E>,
    requires status.is_ok() && capture ==> read.requires(()),
    ensures match status {
        Err(e) => out == Err::<(i32, Vec<u8>), _>(e),
        Ok(code) => if capture {
            exists|data: Result<Vec<u8>, E>| #[trigger] read.ensures((), data)
                && out == match data { Ok(bytes) => Ok((code, bytes)), Err(e) => Err(e) }
        } else {
            out matches Ok((exit, bytes)) && exit == code && bytes@.len() == 0
        },
    },
{
    let code = match status { Ok(code) => code, Err(e) => return Err(e) };
    if !capture { return Ok((code, Vec::new())); }
    let data = read();
    assert(read.ensures((), data));
    match data { Ok(bytes) => Ok((code, bytes)), Err(e) => Err(e) }
}

/// Header construction precedes this step. Even a failed body conversion
/// consumes the payload, while a bodyless request keeps urllib's default method.
pub(super) fn attach_body<'a, T, E, W>(pending: &mut Option<T>, method: &'a str, write: W)
    -> (out: Result<(), E>)
    where W: FnOnce(T, &'a str) -> Result<(), E>,
    requires forall|value: T| write.requires((value, method)),
    ensures *final(pending) == None::<T>,
        match *old(pending) {
            None => out == Ok::<(), E>(()),
            Some(value) => write.ensures((value, method), out),
        },
{
    match pending.take() {
        Some(value) => write(value, method),
        None => Ok(()),
    }
}

pub fn http_exit(status: i32) -> (exit: i32)
    ensures exit == if status < 400 { 0int } else { 1int },
{ if status >= 400 { 1 } else { 0 } }

pub fn judge_result(code: i32, consumes_json: bool) -> (parse: Option<bool>)
    ensures parse == (if code == 0 { Some(consumes_json) } else { None }),
{ if code != 0 { None } else { Some(consumes_json) } }

pub open spec fn consumes_output(command: &str, kind: &str) -> bool {
    !(command@ == "template-run-v1"@ || command@ == "template-release-v1"@
        || command@ == "template-acceptance-v1"@
        || (command@ == "template-promotion-v1"@ && (kind@ == "contains"@ || kind@ == "adopted"@))
        || (command@ == "template-publication-v1"@ && (kind@ == "ref"@ || kind@ == "checksums"@)))
}
/// The original Python caller parsed JSON only when it consumed a judge's result.
pub fn read_judge_output(command: &str, kind: &str) -> (parse: bool)
    ensures parse == consumes_output(command, kind),
{
    !(equal(command,"template-run-v1") || equal(command,"template-release-v1")
        || equal(command,"template-acceptance-v1")
        || (equal(command,"template-promotion-v1") && (equal(kind,"contains") || equal(kind,"adopted")))
        || (equal(command,"template-publication-v1") && (equal(kind,"ref") || equal(kind,"checksums"))))
}

/// Apply the subprocess contract to the original request. A Python exception
/// carries its traceback site separately from an ordinary judge rejection.
pub(super) fn invoke_judge<'a, I, C, T, E, S, R, D, F>(
    command: &'a str, kind: &str, input: I, null: T,
    spawn: S, stderr: R, decode: D, fallback: F,
) -> (out: Result<Result<T, String>, (E, Option<&'static str>)>)
    where S: FnOnce(&'static str, &'a str, I) -> Result<(C, i32), E>,
          R: FnOnce(C) -> Result<String, E>,
          D: FnOnce(C) -> Result<Result<T, String>, E>,
          F: FnOnce(&'a str, i32) -> String,
    requires spawn.requires(("chrono-host-release", command, input)),
        forall|child: C| stderr.requires((child,)),
        forall|child: C| decode.requires((child,)),
        forall|code: i32| fallback.requires((command, code)),
    ensures exists|start: Result<(C, i32), E>|
        #[trigger] spawn.ensures(("chrono-host-release", command, input), start)
        && match start {
            Err(e) => out == Err::<Result<T, String>, _>((e, Some("judge.spawn"))),
            Ok((child, code)) => if code != 0 {
                exists|reason: Result<String, E>| #[trigger] stderr.ensures((child,), reason)
                    && match reason {
                        Err(e) => out == Err::<Result<T, String>, _>((e, Some("judge.spawn"))),
                        Ok(text) => out matches Ok(Err(msg)) && (if text@.len() == 0 {
                            fallback.ensures((command, code), msg)
                        } else { msg == text }),
                    }
            } else if !consumes_output(command, kind) {
                out == Ok::<_, (E, Option<&'static str>)>(Ok::<T, String>(null))
            } else {
                exists|data: Result<Result<T, String>, E>| #[trigger] decode.ensures((child,), data)
                    && match data {
                        Ok(reply) => out == Ok::<_, (E, Option<&'static str>)>(reply),
                        Err(e) => out == Err::<Result<T, String>, _>((e,
                            if command@ == "template-promotion-v1"@ && kind@ == "event"@ {
                                Some("route.output")
                            } else { None })),
                    }
            },
        },
{
    let read = read_judge_output(command, kind);
    let started = spawn("chrono-host-release", command, input);
    assert(spawn.ensures(("chrono-host-release", command, input), started));
    let (child, code) = match started {
        Err(e) => return Err((e, Some("judge.spawn"))),
        Ok(pair) => pair,
    };
    match judge_result(code, read) {
        None => {
            let reason = stderr(child);
            assert(stderr.ensures((child,), reason));
            let text = match reason {
                Err(e) => return Err((e, Some("judge.spawn"))),
                Ok(s) => s,
            };
            if text.is_empty() {
                Ok(Err(fallback(command, code)))
            } else {
                Ok(Err(text))
            }
        },
        Some(false) => Ok(Ok(null)),
        Some(true) => {
            let data = decode(child);
            assert(decode.ensures((child,), data));
            match data {
                Ok(reply) => Ok(reply),
                Err(e) => {
                    let site = if equal(command, "template-promotion-v1") && equal(kind, "event") {
                        Some("route.output")
                    } else { None };
                    Err((e, site))
                },
            }
        },
    }
}

/// A mismatched call consumes the same first fixture as a successful call.
/// The preview has five judge calls and two API reads, in independent queues.
pub(super) fn take_next<T>(queue: &mut Vec<T>) -> (next: Option<T>)
    ensures if old(queue)@.len() == 0 {
        next == None::<T> && final(queue)@ == old(queue)@
    } else {
        next == Some(old(queue)@[0]) && final(queue)@ == old(queue)@.drop_first()
    },
{
    if queue.is_empty() { None } else { Some(queue.remove(0)) }
}

pub(super) fn preview_command(promotion: bool) -> (name: &'static str)
    ensures name@ == if promotion { "template-promotion-v1"@ } else { "template-run-v1"@ },
{
    if promotion { "template-promotion-v1" } else { "template-run-v1" }
}

/// JSON equivalence is supplied by serde_json::Value at the call boundary.
pub(super) fn judge_reply<T>(name: &str, command: &str, same_input: bool, output: T)
    -> (result: Option<T>)
    ensures result == if name@ == command@ && same_input { Some(output) } else { None::<T> },
{
    if equal(name, command) && same_input { Some(output) } else { None }
}

pub(super) fn run_reply<T, E>(reply: Result<T, E>) -> (result: Result<(), E>)
    ensures result == match reply {
        Ok(_) => Ok::<(), E>(()),
        Err(e) => Err::<(), E>(e),
    },
{
    match reply { Ok(_) => Ok(()), Err(e) => Err(e) }
}

pub(super) fn api_read<T, E, F: FnOnce() -> Result<T, E>>(
    program: &str, args: &[String], path: &str, encode: F,
) -> (reply: Option<Result<(i32, T), E>>)
    requires encode.requires(()),
    ensures if program@ == "gh"@ && args.len() == 2 && args@[0]@ == "api"@ && args@[1]@ == path@ {
        exists|encoded: Result<T, E>| #[trigger] encode.ensures((), encoded)
            && reply == Some(match encoded {
                Ok(bytes) => Ok::<(i32, T), E>((0i32, bytes)),
                Err(e) => Err::<(i32, T), E>(e),
            })
    } else {
        reply == None::<Result<(i32, T), E>>
    },
{
    if !equal(program, "gh") || args.len() != 2 || !equal(args[0].as_str(), "api")
        || !equal(args[1].as_str(), path) {
        return None;
    }
    let encoded = encode();
    assert(encode.ensures((), encoded));
    Some(match encoded { Ok(bytes) => Ok((0, bytes)), Err(e) => Err(e) })
}

pub(super) fn reject_write(json: &str) -> (out: Result<String, String>)
    ensures out matches Err(e) && e@ == "release plan unexpectedly attempted to write "@ + json@,
{
    let mut message = "release plan unexpectedly attempted to write ".to_string();
    message.push_str(json);
    Err(message)
}

pub(super) fn preview_fields<'a>(sha: &'a str, stable: &str)
    -> (fields: (&'static str, &'a str, String))
    ensures fields.0@ == "preview"@, fields.1@ == sha@, fields.2@ == stable@ + "-alpha.15"@,
{
    let mut tag = stable.to_string();
    tag.push_str("-alpha.15");
    ("preview", sha, tag)
}

/// Preserve a field assertion failure even when a queue still has unused replies.
pub(super) fn finish_preview<E, F: FnOnce(bool) -> Result<(), E>>(
    fields: Result<(), E>, reads: usize, calls: usize, check: F,
) -> (result: Result<(), E>)
    requires fields.is_ok() ==> check.requires((reads == 0 && calls == 0,)),
    ensures match fields {
        Err(e) => result == Err::<(), E>(e),
        Ok(()) => check.ensures((reads == 0 && calls == 0,), result),
    },
{
    match fields {
        Err(e) => Err(e),
        Ok(()) => check(reads == 0 && calls == 0),
    }
}

}

#[cfg(not(verus_keep_ghost))]
use super::{Commands, PlanJudge, Reply};
#[cfg(not(verus_keep_ghost))]
use serde_json::Value;

#[cfg(not(verus_keep_ghost))]
type Request = (&'static str, Value, Value);

#[cfg(not(verus_keep_ghost))]
pub(super) struct Judge(pub(super) Vec<Request>);

#[cfg(not(verus_keep_ghost))]
impl Judge {
    // verus-boundary e115225984c468e33f4286c148a997ea10a9326116f4ff060610f68cc9bc2def Supply serde_json equality and format errors for the verified FIFO and reply selection.
    fn consume(&mut self, command: &str, request: Value) -> Result<Value, String> {
        let (name, input, output) = take_next(&mut self.0)
            .ok_or_else(|| format!("unexpected release command {command}"))?;
        judge_reply(name, command, input == request, output)
            .ok_or_else(|| format!("expected {name} {input}, received {command} {request}"))
    }
}

#[cfg(not(verus_keep_ghost))]
impl PlanJudge for Judge {
    // verus-boundary 5aba9e15131bb0f37a0b46d377da19f40d51d6083d5e291fe8b699c7e1a5f15d Forward the promotion request using the verified command.
    fn promotion(&mut self, request: Value) -> Result<Value, String> {
        self.consume(preview_command(true), request)
    }
    // verus-boundary d99506bb9fd97decef39c55acaa467cf61c371ce3b486448692631a76e840ff1 Forward the run request and discard only a successful JSON reply.
    fn run(&mut self, request: Value) -> Result<(), String> {
        run_reply(self.consume(preview_command(false), request))
    }
}

#[cfg(not(verus_keep_ghost))]
pub(super) struct Api(pub(super) Vec<(String, Value)>);

#[cfg(not(verus_keep_ghost))]
impl Commands for Api {
    // verus-boundary 02d5b4f87a2922e4554d465a3e7578be0bbaed9705a6ed7bc92fe55f4ab2e852 Serialize the selected JSON response and adapt the verified read result to Host Release.
    fn execute(&mut self, program: &str, args: &[String]) -> Result<Reply, String> {
        let (path, response) = take_next(&mut self.0)
            .ok_or_else(|| format!("unexpected API request {program} {args:?}"))?;
        let (exit, stdout) = api_read(program, args, &path, || serde_json::to_vec(&response))
            .ok_or_else(|| format!("expected gh api {path}, received {program} {args:?}"))?
            .map_err(|e| e.to_string())?;
        Ok(Reply { exit, stdout })
    }
    // verus-boundary 699102277c27b13eefb379a9a6fcce2755da4c7085a2e34bdff96f39589500f5 Render the supplied JSON for the unconditional read-only refusal.
    fn body(&mut self, value: &Value) -> Result<String, String> {
        reject_write(&value.to_string())
    }
}
