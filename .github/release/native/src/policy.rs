#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {

fn equal(left: &str, right: &str) -> (same: bool)
    ensures same == (left@ == right@),
{ left.to_string() == right.to_string() }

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
