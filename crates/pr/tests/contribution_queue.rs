#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::policy;
#[cfg(not(verus_keep_ghost))]
use chrono_pr::verified_snapshot as policy;

verus! {
#[cfg_attr(not(verus_keep_ghost), test)]
fn contribution_queue_requires_refreshed_identity_and_bound_evidence() {
    let value = policy::queue_checks_supported(true, true, true, true);
    assert(value);
    let value = policy::queue_checks_supported(true, false, true, true);
    assert(!value);
    let value = policy::queue_rule_supported(true, false, true, true);
    assert(!value);
    let value = policy::queue_check_passed(true, false);
    assert(!value);
    let (policy_changed, checks_changed, identity_changed, ready) =
        policy::queue_refresh(false, false, true);
    assert(policy_changed && !checks_changed && !identity_changed && !ready);
    let (_, _, changed, eligible) = policy::queue_refresh(true, true, false);
    assert(changed && !eligible);
    let (_, _, _, passed) = policy::queue_refresh(true, true, true);
    assert(passed);
    let (grew, incomplete, complete) = policy::queue_page_state(99, Some(100), true);
    assert(!grew && incomplete && !complete);
    let (_, _, exact) = policy::queue_page_state(100, Some(100), false);
    assert(exact);
}
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
use serde_json::{Value, json};
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
use std::{collections::BTreeSet, fs, os::unix::fs::symlink, path::Path, process::Command};
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
use tempfile::tempdir;

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
const REPO: &str = "the-omega-institute/trureturing";
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
const ROOT: &str = "/repos/the-omega-institute/trureturing";
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/contribution-queue.json")).unwrap()
}
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
fn run(changes: impl Fn(&str, usize, &mut Value), focused: bool) -> (i32, Value, Vec<String>) {
    let tmp = tempdir().unwrap();
    let data = fixture();
    let source = Path::new(env!("CARGO_BIN_EXE_chrono-pr-test-gh"));
    symlink(source, tmp.path().join("gh")).unwrap();
    let pulls = format!("{ROOT}/pulls");
    let pr = format!("{pulls}/7");
    let issues = format!("{ROOT}/issues");
    let protect = format!("{ROOT}/branches/dev/protection");
    let rules = format!("{ROOT}/rules/branches/dev");
    let checks = format!("{ROOT}/commits/{}/check-runs", "a".repeat(40));
    let status = format!("{ROOT}/commits/{}/status", "a".repeat(40));
    let owner = [
        "/user",
        "/user/memberships/orgs/the-omega-institute",
        "/orgs/the-omega-institute/members",
    ];
    let mut paths = owner.to_vec();
    paths.push(ROOT);
    if !focused {
        paths.push(&pulls);
    }
    paths.extend([pr.as_str(), &protect, &rules, &checks, &status, &checks]);
    if !focused {
        paths.push(&issues);
    }
    paths.extend([protect.as_str(), &rules, &checks, &status, &checks, &pr]);
    paths.extend(owner);
    let mut steps = vec![];
    for (i, path) in paths.iter().enumerate() {
        let mut value = data[path].clone();
        let count = paths[..i]
            .iter()
            .filter(|previous| *previous == path)
            .count();
        changes(path, count, &mut value);
        steps.push(json!({"prefix":["api","--hostname"],"stdout":value.to_string()}));
    }
    fs::write(
        tmp.path().join("steps.json"),
        serde_json::to_vec(&steps).unwrap(),
    )
    .unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_chrono-pr"));
    command
        .current_dir(tmp.path())
        .env("PATH", tmp.path())
        .args(["contribution-queue", "--repo", REPO]);
    if focused {
        command.args(["--pr", "7"]);
    }
    let result = command.output().unwrap();
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    let mut nonces = BTreeSet::new();
    let calls = fs::read_to_string(tmp.path().join("calls.jsonl"))
        .unwrap()
        .lines()
        .map(|line| {
            let call: Value = serde_json::from_str(line).unwrap();
            let argv = call["args"].as_array().unwrap();
            assert_eq!(
                &argv[..5],
                &json!(["api", "--hostname", "github.com", "--method", "GET"])
                    .as_array()
                    .unwrap()[..]
            );
            let (path, query) = argv
                .last()
                .unwrap()
                .as_str()
                .unwrap()
                .split_once('?')
                .unwrap();
            let nonce = query
                .split('&')
                .find_map(|p| p.strip_prefix("_cq_observation="))
                .unwrap();
            assert!(nonce.len() == 32 && nonces.insert(nonce.to_owned()));
            path.to_string()
        })
        .collect::<Vec<_>>();
    assert_eq!(calls, paths);
    (result.status.code().unwrap(), report, calls)
}
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn full_snapshot_separates_external_issues_and_ready_prs() {
    let (code, v, _) = run(|_, _, _| {}, false);
    assert_eq!(code, 0);
    assert_eq!(v["schema_version"], "contribution-queue.v1");
    assert_eq!(v["excluded_owners"], json!({"prs":1,"issues":1}));
    assert_eq!(v["prs"]["ready"][0]["number"], 7);
    assert_eq!(v["prs"]["waiting"], json!([]));
    assert_eq!(v["issues"]["triage"][0]["number"], 11);
}
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn focused_snapshot_invalidates_an_identity_change() {
    let (code, v, calls) = run(
        |path, ordinal, val| {
            if path.ends_with("/pulls/7") && ordinal == 1 {
                val["draft"] = json!(true);
            }
        },
        true,
    );
    assert_eq!(code, 0);
    assert_eq!(v["prs"]["ready"], json!([]));
    assert_eq!(
        v["prs"]["waiting"][0]["reasons"],
        json!([{"code":"snapshot_changed"}])
    );
    assert_eq!(v["snapshot"]["issues_scanned"], false);
    assert!(!calls.iter().any(|p| p.ends_with("/issues")));
}
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn changed_owner_roster_discards_completed_classifications() {
    let (code, v, _) = run(
        |path, ordinal, val| {
            if path.ends_with("/members") && ordinal == 1 {
                val.as_array_mut()
                    .unwrap()
                    .push(json!({"login":"second-owner"}));
            }
        },
        true,
    );
    assert_eq!(code, 2);
    assert_eq!(v["error"]["code"], "owner_snapshot_changed");
    assert_eq!(v["prs"], json!({"ready":[],"waiting":[]}));
    assert_eq!(v["issues"]["triage"], json!([]));
}
