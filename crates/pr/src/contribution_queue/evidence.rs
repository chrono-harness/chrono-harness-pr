#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
/// Equal IDs retain the final API occurrence, as in Iterator::max_by_key.
pub enum CheckSelection { Missing, Mismatch, Latest(usize) }

pub fn select_check(rows: &[(u64, bool)]) -> (choice: CheckSelection)
    ensures match choice {
        CheckSelection::Missing => rows.len() == 0,
        CheckSelection::Mismatch => exists|i:int| 0 <= i < rows.len()
            && (rows@[i].0 == 0 || !rows@[i].1),
        CheckSelection::Latest(k) => {
            &&& k < rows.len()
            &&& forall|i:int| 0 <= i < rows.len() ==> (rows@[i].0 > 0 && rows@[i].1
                && rows@[i].0 <= rows@[k as int].0 && (i > k ==> rows@[i].0 < rows@[k as int].0))
        },
    },
{
    latest(rows, true)
}

pub(crate) open spec fn last_max(rows: Seq<(u64, bool)>, k: int) -> bool {
    &&& 0 <= k < rows.len()
    &&& forall|i: int| 0 <= i < rows.len() ==>
        (#[trigger] rows[i]).0 <= rows[k].0 && (i > k ==> rows[i].0 < rows[k].0)
}

/// A legacy status has no check-run source to validate. Its flag records
/// success, which matters only on the latest row. Every ID must be orderable.
pub(crate) fn status_conflict(rows: &[(u64, bool)])
    -> (out: std::result::Result<Option<usize>, ()>)
    ensures
        out.is_err() == (exists|i:int| 0 <= i < rows.len() && rows@[i].0 == 0),
        match out {
            Err(()) => true,
            Ok(None) => rows.len() == 0 ||
                exists|k: int| #[trigger] last_max(rows@, k) && rows@[k].1,
            Ok(Some(k)) => last_max(rows@, k as int) && !rows@[k as int].1,
        },
{
    match latest(rows, false) {
        CheckSelection::Mismatch => Err(()),
        CheckSelection::Missing => Ok(None),
        CheckSelection::Latest(k) => {
            assert(last_max(rows@, k as int));
            Ok(if rows[k].1 { None } else { Some(k) })
        }
    }
}

/// Only check runs need the matching-head observation before selection.
fn latest(rows: &[(u64, bool)], require_head: bool) -> (choice: CheckSelection)
    ensures match choice {
        CheckSelection::Missing => rows.len() == 0,
        CheckSelection::Mismatch => exists|i:int| 0 <= i < rows.len()
            && (rows@[i].0 == 0 || (require_head && !rows@[i].1)),
        CheckSelection::Latest(k) => {
            &&& k < rows.len()
            &&& forall|i:int| 0 <= i < rows.len() ==> (rows@[i].0 > 0 && (require_head ==> rows@[i].1)
                && rows@[i].0 <= rows@[k as int].0 && (i > k ==> rows@[i].0 < rows@[k as int].0))
        },
    },
{
    if rows.len() == 0 { return CheckSelection::Missing; }
    let mut k = 0;
    let mut i = 0;
    while i < rows.len()
        invariant
            i <= rows.len(), k < rows.len(), k <= i, i > 0 ==> k < i,
            forall|j:int| 0 <= j < i ==> (rows@[j].0 > 0 && (require_head ==> rows@[j].1)
                && rows@[j].0 <= rows@[k as int].0 && (j > k ==> rows@[j].0 < rows@[k as int].0)),
        decreases rows.len() - i,
    {
        if rows[i].0 == 0 || (require_head && !rows[i].1) {
            assert(rows@[i as int].0 == 0 || (require_head && !rows@[i as int].1));
            return CheckSelection::Mismatch;
        }
        if rows[i].0 >= rows[k].0 { k = i; }
        i += 1;
    }
    CheckSelection::Latest(k)
}

/// Match only the required Actions source. A same-name row from a
/// different app cannot satisfy or invalidate that requirement.
pub(crate) fn required_run(same_name: bool, app: Option<u64>, required: Option<u64>) -> (ok: bool)
    ensures ok == (same_name && app == Some(15368u64) && required == Some(15368u64)),
{
    same_name && from_actions(required) && app == required
}

pub(crate) fn from_actions(id: Option<u64>) -> (yes: bool)
    ensures yes == (id == Some(15368u64)),
{
    id == Some(15368)
}

/// Every protected check and every active rule must pass its own predicate.
pub(crate) fn all_rows<F: Fn(usize) -> bool>(len: usize, accepts: F) -> (ok: bool)
    requires forall|i: usize| i < len ==> accepts.requires((i,)),
    ensures
        ok ==> forall|i: usize| i < len ==> accepts.ensures((i,), true),
        !ok ==> exists|i: usize| i < len && accepts.ensures((i,), false),
{
    let mut i = 0;
    while i < len
        invariant
            i <= len,
            forall|j: usize| j < len ==> accepts.requires((j,)),
            forall|j: usize| j < i ==> accepts.ensures((j,), true),
        decreases len - i,
    {
        let accepted = accepts(i);
        assert(accepts.ensures((i,), accepted));
        if !accepted { return false; }
        i += 1;
    }
    true
}

pub(crate) fn protected_set(count: usize, distinct: Option<usize>, bound: bool,
    declared: bool, same: bool) -> (ok: bool)
    ensures ok == (count > 0 && distinct == Some(count) && bound && declared && same),
{
    queue_checks_supported(count != 0, bound, declared && same, distinct == Some(count))
}

pub(crate) fn policy_failures(rules: usize, supported: bool, rules_supported: bool, strict: Option<bool>)
    -> (rejected: (bool, bool, bool))
    ensures
        rejected.0 == (rules > 0 && !(supported && rules_supported)),
        rejected.1 == (strict != Some(false)), rejected.2 == !supported,
        (!rejected.0 && !rejected.1 && !rejected.2)
            == (supported && strict == Some(false) && (rules == 0 || rules_supported)),
{ (rules != 0 && (!supported || !rules_supported), strict != Some(false), !supported) }

/// An empty list permits the subsequent CI read.
fn policy_codes(rules: usize, supported: bool, rules_supported: bool, strict: Option<bool>)
    -> (codes: Vec<&'static str>)
    ensures
        codes@ == ({
            let c = Seq::<&str>::empty();
            let c = if rules > 0 && !(supported && rules_supported) {
                c.push("unsupported_rulesets")
            } else { c };
            let c = if strict != Some(false) { c.push("unsupported_strict_policy") } else { c };
            if !supported { c.push("unsupported_required_checks") } else { c }
        }),
        codes.len() == 0 <==> supported && strict == Some(false) && (rules == 0 || rules_supported),
{
    let (rules_failed, strict_failed, checks_failed) =
        policy_failures(rules, supported, rules_supported, strict);
    let mut codes = Vec::new();
    if rules_failed { codes.push("unsupported_rulesets"); }
    if strict_failed { codes.push("unsupported_strict_policy"); }
    if checks_failed { codes.push("unsupported_required_checks"); }
    codes
}

/// The queue models only an exact, nonempty set of protected Actions checks.
pub fn queue_checks_supported(nonempty: bool, actions_bound: bool, same_contexts: bool, unique: bool) -> (accepted: bool)
    ensures accepted == (nonempty && actions_bound && same_contexts && unique),
{
    nonempty && actions_bound && same_contexts && unique
}

pub fn queue_rule_supported(check_rule: bool, non_strict: bool, actions_bound: bool, same_contexts: bool) -> (accepted: bool)
    ensures accepted == (check_rule && non_strict && actions_bound && same_contexts),
{
    check_rule && non_strict && actions_bound && same_contexts
}

pub fn queue_check_passed(completed: bool, success: bool) -> (accepted: bool)
    ensures accepted == (completed && success),
{
    completed && success
}

/// Only a selected run can supply evidence. Keep its index even when it fails.
fn check_result<F: FnOnce(usize) -> (bool, bool)>(choice: CheckSelection, read: F)
    -> (out: (Option<usize>, Option<&'static str>))
    requires choice matches CheckSelection::Latest(k) ==> read.requires((k,)),
    ensures match choice {
        CheckSelection::Missing => out == (None::<usize>, Some("required_check_missing")),
        CheckSelection::Mismatch => out == (None::<usize>, Some("required_check_source_mismatch")),
        CheckSelection::Latest(k) => out.0 == Some(k) && exists|state:(bool,bool)|
            #[trigger] read.ensures((k,), state) && out.1 == if state.0 && state.1 {
                None
            } else { Some("required_check_not_successful") },
    },
{
    match choice {
        CheckSelection::Missing => (None, Some("required_check_missing")),
        CheckSelection::Mismatch => (None, Some("required_check_source_mismatch")),
        CheckSelection::Latest(k) => {
            let state = read(k);
            assert(read.ensures((k,), state));
            let code = if queue_check_passed(state.0, state.1) {
                None
            } else { Some("required_check_not_successful") };
            (Some(k), code)
        },
    }
}

/// A changed reread is additional evidence, even after earlier failures.
pub(crate) fn finish_ci<T, F: FnOnce() -> T>(stable: bool, reasons: &mut Vec<T>, changed: F)
    requires changed.requires(()),
    ensures
        stable ==> final(reasons)@ == old(reasons)@,
        !stable ==> exists|reason: T| #[trigger] changed.ensures((), reason)
            && final(reasons)@ == old(reasons)@.push(reason),
{
    if !stable {
        let reason = changed();
        assert(changed.ensures((), reason));
        reasons.push(reason);
    }
}
}

#[cfg(not(verus_keep_ghost))]
use super::transport::{GitHub, encoded, fingerprint};
#[cfg(not(verus_keep_ghost))]
use super::{Error, Result, text};
#[cfg(not(verus_keep_ghost))]
use serde_json::{Value, json};
#[cfg(not(verus_keep_ghost))]
use std::collections::BTreeSet;

#[cfg(not(verus_keep_ghost))]
// verus-boundary 65c52d5bd54bb2f118bed3848bf90d5b3e3807b535ae0ce81dc54d32cd660ea2 Project string fields and collect names accepted by nonempty_check_name.
fn contexts(checks: &[Value]) -> Option<Vec<&str>> {
    checks
        .iter()
        .map(|v| {
            v["context"]
                .as_str()
                .filter(|s| crate::verified_snapshot::nonempty_check_name(s))
        })
        .collect()
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 9c98ff29c9ecfc6ae2eb9c84b8abd007cc6c85b9b5ef04baf0ceb51e7c1c9eff Supply observed rule and context sets to policy_codes and serialize the ordered reasons.
pub(super) fn policy(api: &GitHub, root: &str, branch: &str) -> Result<Value> {
    let branch = encoded(branch);
    let protection = api.get(&format!("{root}/branches/{branch}/protection"), &[])?;
    let rules = api.pages(&format!("{root}/rules/branches/{branch}"), None, &[])?;
    let required = &protection["required_status_checks"];
    let absent = Vec::new();
    let entries = required.get("checks").cloned().unwrap_or_else(|| json!([]));
    let checks = entries.as_array().unwrap_or(&absent);
    let names = contexts(checks);
    let declared = required
        .get("contexts")
        .map(|v| {
            v.as_array().and_then(|list| {
                list.iter()
                    .map(Value::as_str)
                    .collect::<Option<BTreeSet<_>>>()
            })
        })
        .unwrap_or(Some(BTreeSet::new()));
    let observed = names
        .as_ref()
        .map(|v| v.iter().copied().collect::<BTreeSet<_>>());
    let supported = protected_set(
        checks.len(),
        observed.as_ref().map(BTreeSet::len),
        all_rows(checks.len(), |i| from_actions(checks[i]["app_id"].as_u64())),
        declared.is_some(),
        declared == observed,
    );
    let mut expected = names.unwrap_or_default();
    if !rules.is_empty() {
        expected.sort_unstable();
    }
    let rules_supported = all_rows(rules.len(), |i| {
        let rule = &rules[i];
        let settings = &rule["parameters"];
        let entries = settings["required_status_checks"].as_array();
        let mut rule_names = entries.and_then(|set| contexts(set));
        if let Some(list) = &mut rule_names {
            list.sort_unstable();
        }
        queue_rule_supported(
            rule["type"] == "required_status_checks",
            settings["strict_required_status_checks_policy"] == false,
            entries.is_some_and(|list| {
                all_rows(list.len(), |j| {
                    from_actions(list[j]["integration_id"].as_u64())
                })
            }),
            rule_names.as_ref() == Some(&expected),
        )
    });
    let reasons: Vec<_> = policy_codes(
        rules.len(),
        supported,
        rules_supported,
        required["strict"].as_bool(),
    )
    .into_iter()
    .map(|code| json!({"code":code}))
    .collect();
    let fp = fingerprint(&json!({"protection":protection,"active_rules":rules}));
    Ok(
        json!({"fingerprint":fp,"strict":required["strict"],"required_checks":entries,"active_rules_count":rules.len(),"reasons":reasons}),
    )
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 18a9598c0745908c1ea0a567267c1307213e451e0e5319ae6a31b1f3d2aad030 Decode runs for select_check and check_result, project status_conflict and pass the reread to finish_ci.
pub(super) fn ci(
    api: &GitHub,
    root: &str,
    pr: &Value,
    policy: &Value,
) -> Result<(Value, Vec<Value>)> {
    let head = text(&pr["head"]["sha"])?;
    let path = format!("{root}/commits/{head}/check-runs");
    let checks = api.pages(&path, Some("check_runs"), &[("filter", "all")])?;
    let mut evidence = vec![];
    let mut reasons = vec![];
    let required = policy["required_checks"]
        .as_array()
        .ok_or_else(Error::response)?;
    for requirement in required {
        let context = text(&requirement["context"])?;
        let (matching, observations): (Vec<_>, Vec<_>) = checks
            .iter()
            .filter(|item| {
                required_run(
                    item["name"] == context,
                    item["app"]["id"].as_u64(),
                    requirement["app_id"].as_u64(),
                )
            })
            .map(|item| {
                (
                    item,
                    (item["id"].as_u64().unwrap_or(0), item["head_sha"] == head),
                )
            })
            .unzip();
        let (selected, failure) = check_result(select_check(&observations), |index| {
            let row = matching[index];
            (row["status"] == "completed", row["conclusion"] == "success")
        });
        evidence.extend(selected.map(|index| {
            let latest = matching[index];
            json!({"context":context,"app_id":requirement["app_id"],"check_run_id":latest["id"],"status":latest["status"],"conclusion":latest["conclusion"]})
        }));
        reasons.extend(failure.map(|code| json!({"code":code,"context":context})));
    }
    let statuses = api.pages(
        &format!("{root}/commits/{head}/status"),
        Some("statuses"),
        &[],
    )?;
    for requirement in required {
        let context = text(&requirement["context"])?;
        let (matching, observations): (Vec<_>, Vec<_>) = statuses
            .iter()
            .filter(|s| s["context"] == context)
            .map(|s| (s, (s["id"].as_u64().unwrap_or(0), s["state"] == "success")))
            .unzip();
        let conflict = status_conflict(&observations).map_err(|()| Error::response())?;
        reasons.extend(conflict.map(|index| {
            let latest = matching[index];
            json!({"code":"required_status_not_successful","context":context,"status_id":latest["id"],"state":latest["state"]})
        }));
    }
    let stable = api.pages(&path, Some("check_runs"), &[("filter", "all")])? == checks;
    finish_ci(stable, &mut reasons, || json!({"code":"ci_changed"}));
    Ok((
        json!({"check_attachment_sha":head,"checks":evidence}),
        reasons,
    ))
}
