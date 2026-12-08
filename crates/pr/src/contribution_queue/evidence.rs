#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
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
const ACTIONS: u64 = 15368;

#[cfg(not(verus_keep_ghost))]
fn contexts(checks: &[Value]) -> Option<Vec<&str>> {
    checks
        .iter()
        .map(|v| v["context"].as_str().filter(|s| !s.is_empty()))
        .collect()
}

#[cfg(not(verus_keep_ghost))]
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
    let supported = queue_checks_supported(
        !checks.is_empty(),
        checks.iter().all(|c| c["app_id"].as_u64() == Some(ACTIONS)),
        declared.is_some() && declared == observed,
        observed.as_ref().is_some_and(|v| v.len() == checks.len()),
    );
    let mut reasons = Vec::new();
    if !rules.is_empty()
        && (!supported
            || !rules.iter().all(|rule| {
                let settings = &rule["parameters"];
                let entries = settings["required_status_checks"].as_array();
                let mut rule_names = entries.and_then(|set| contexts(set));
                if let Some(list) = &mut rule_names {
                    list.sort_unstable();
                }
                let mut expected = names.clone().unwrap_or_default();
                expected.sort_unstable();
                queue_rule_supported(
                    rule["type"] == "required_status_checks",
                    settings["strict_required_status_checks_policy"] == false,
                    entries.is_some_and(|list| {
                        list.iter()
                            .all(|c| c["integration_id"].as_u64() == Some(ACTIONS))
                    }),
                    rule_names.as_ref() == Some(&expected),
                )
            }))
    {
        reasons.push(json!({"code":"unsupported_rulesets"}));
    }
    if required["strict"] != false {
        reasons.push(json!({"code":"unsupported_strict_policy"}));
    }
    if !supported {
        reasons.push(json!({"code":"unsupported_required_checks"}));
    }
    let fp = fingerprint(&json!({"protection":protection,"active_rules":rules}));
    Ok(
        json!({"fingerprint":fp,"strict":required["strict"],"required_checks":entries,"active_rules_count":rules.len(),"reasons":reasons}),
    )
}

#[cfg(not(verus_keep_ghost))]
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
        let matching: Vec<_> = checks
            .iter()
            .filter(|item| item["name"] == context && item["app"]["id"] == requirement["app_id"])
            .collect();
        if matching.is_empty() {
            reasons.push(json!({"code":"required_check_missing","context":context}));
            continue;
        }
        if !matching
            .iter()
            .all(|item| item["id"].as_u64().is_some_and(|n| n > 0) && item["head_sha"] == head)
        {
            reasons.push(json!({"code":"required_check_source_mismatch","context":context}));
            continue;
        }
        let latest = matching
            .into_iter()
            .max_by_key(|item| item["id"].as_u64())
            .unwrap();
        evidence.push(json!({"context":context,"app_id":requirement["app_id"],"check_run_id":latest["id"],"status":latest["status"],"conclusion":latest["conclusion"]}));
        if !queue_check_passed(
            latest["status"] == "completed",
            latest["conclusion"] == "success",
        ) {
            reasons.push(json!({"code":"required_check_not_successful","context":context}));
        }
    }
    let statuses = api.pages(
        &format!("{root}/commits/{head}/status"),
        Some("statuses"),
        &[],
    )?;
    for requirement in required {
        let context = text(&requirement["context"])?;
        if let Some(latest) = statuses
            .iter()
            .filter(|s| s["context"] == context)
            .max_by_key(|s| s["id"].as_u64().unwrap_or(0))
            .filter(|s| s["state"] != "success")
        {
            reasons.push(json!({"code":"required_status_not_successful","context":context,"status_id":latest["id"],"state":latest["state"]}));
        }
    }
    if api.pages(&path, Some("check_runs"), &[("filter", "all")])? != checks {
        reasons.push(json!({"code":"ci_changed"}));
    }
    Ok((
        json!({"check_attachment_sha":head,"checks":evidence}),
        reasons,
    ))
}
