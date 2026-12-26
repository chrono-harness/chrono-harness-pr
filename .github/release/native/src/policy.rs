#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {

fn equal(left: &str, right: &str) -> (same: bool)
    ensures same == (left@ == right@),
{ left.to_string() == right.to_string() }

pub fn publication_http(args: &[String]) -> (http: bool)
    ensures http == (args.len() >= 5 && args@[0]@ == "api"@
        && args@[1]@ == "--method"@ && args@[4]@ == "--include"@),
{
    args.len() >= 5 && equal(args[0].as_str(), "api")
        && equal(args[1].as_str(), "--method") && equal(args[4].as_str(), "--include")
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
