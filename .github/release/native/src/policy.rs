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

/// The original Python caller parsed JSON only when it consumed a judge's result.
pub fn read_judge_output(command: &str, kind: &str) -> (parse: bool)
    ensures parse == !(command@ == "template-run-v1"@ || command@ == "template-release-v1"@
        || command@ == "template-acceptance-v1"@
        || (command@ == "template-promotion-v1"@ && (kind@ == "contains"@ || kind@ == "adopted"@))
        || (command@ == "template-publication-v1"@ && (kind@ == "ref"@ || kind@ == "checksums"@))),
{
    !(equal(command,"template-run-v1") || equal(command,"template-release-v1")
        || equal(command,"template-acceptance-v1")
        || (equal(command,"template-promotion-v1") && (equal(kind,"contains") || equal(kind,"adopted")))
        || (equal(command,"template-publication-v1") && (equal(kind,"ref") || equal(kind,"checksums"))))
}

}
