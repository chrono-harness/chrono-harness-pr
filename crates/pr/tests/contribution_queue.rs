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

/// The same non-short page cannot erase an earlier count, and a present
/// ID takes priority over the other available identities.
#[cfg(verus_keep_ghost)]
fn page_totals_and_identity_priority() {
    let first = policy::page_total(true, None, Some(0));
    assert(first == Ok::<Option<u64>, ()>(Some(0)));
    let same = policy::page_total(true, Some(201), Some(201));
    assert(same == Ok::<Option<u64>, ()>(Some(201)));
    let changed = policy::page_total(true, Some(202), Some(201));
    assert(changed.is_err());
    let absent = policy::page_total(true, Some(201), None);
    assert(absent.is_err());
    let plain = policy::page_total(false, None, None);
    assert(plain == Ok::<Option<u64>, ()>(None));
    let id = policy::page_identity(Some(1u64), Some(2), Some(3));
    assert(id == Some(1));
    let login = policy::page_identity(None, Some(2u64), Some(3));
    assert(login == Some(2));
    let number = policy::page_identity(None, None, Some(3u64));
    assert(number == Some(3));
    let fallback = policy::page_identity::<u64>(None, None, None);
    assert(fallback.is_none());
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
    run_responses(changes, focused, |_| None)
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
fn run_responses(
    changes: impl Fn(&str, usize, &mut Value),
    focused: bool,
    edit: impl FnOnce(&mut [Value]) -> Option<usize>,
) -> (i32, Value, Vec<String>) {
    let data = fixture();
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
    let expected = edit(&mut steps).unwrap_or(paths.len());
    replay_prefix(&paths, steps, focused, expected)
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
fn replay(paths: &[&str], steps: Vec<Value>, focused: bool) -> (i32, Value, Vec<String>) {
    replay_prefix(paths, steps, focused, paths.len())
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
fn replay_prefix(
    paths: &[&str],
    steps: Vec<Value>,
    focused: bool,
    expected: usize,
) -> (i32, Value, Vec<String>) {
    let tmp = tempdir().unwrap();
    let source = Path::new(env!("CARGO_BIN_EXE_chrono-pr-test-gh"));
    symlink(source, tmp.path().join("gh")).unwrap();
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
    assert!(result.stderr.is_empty(), "{result:?}");
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    let mut nonces = BTreeSet::new();
    let calls = fs::read_to_string(tmp.path().join("calls.jsonl"))
        .unwrap()
        .lines()
        .enumerate()
        .map(|(i, line)| {
            let call: Value = serde_json::from_str(line).unwrap();
            assert_eq!(call["stdin"], "");
            let argv = call["args"].as_array().unwrap();
            assert_eq!(
                &argv[..argv.len() - 1],
                &json!([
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
                    "Cache-Control: no-cache"
                ])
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
            if path.ends_with("/check-runs") {
                let page = 1 + paths[..i].iter().rev().take_while(|p| **p == path).count();
                assert_eq!(
                    query,
                    format!("filter=all&per_page=100&page={page}&_cq_observation={nonce}")
                );
            }
            path.to_string()
        })
        .collect::<Vec<_>>();
    assert_eq!(calls.as_slice(), &paths[..expected], "{report}");
    (result.status.code().unwrap(), report, calls)
}
#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn incomplete_and_ambiguous_pr_responses_stop_before_policy_reads() {
    let path = format!("{ROOT}/pulls/7");
    let mut missing = fixture()[&path].clone();
    missing["head"].as_object_mut().unwrap().remove("sha");
    let raw = fixture()[&path].to_string();
    let ambiguous = raw.replace(
        r#""login":"contributor""#,
        r#""login":"owner","lo\u0067in":"contributor""#,
    );
    assert_ne!(raw, ambiguous);
    let invalid = format!("GitHub GET returned invalid JSON: {path}");
    for (response, message) in [
        (
            missing.to_string(),
            "GitHub evidence shape was incomplete; retry or inspect API permissions",
        ),
        ("{".to_string(), invalid.as_str()),
        (ambiguous, invalid.as_str()),
    ] {
        let (code, result, _) = run_responses(
            |_, _, _| {},
            true,
            |steps| {
                assert_eq!(steps[4]["stdout"], raw);
                steps[4]["stdout"] = json!(response);
                Some(5)
            },
        );
        assert_eq!(code, 2);
        assert_eq!(result["schema_version"], "contribution-queue.v1");
        assert_eq!(result["status"], "error");
        assert_eq!(
            result["error"],
            json!({"code":"invalid_api_response","message":message})
        );
        assert_eq!(result["prs"], json!({"ready":[],"waiting":[]}));
        assert_eq!(result["issues"]["triage"], json!([]));
    }
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn unavailable_gh_discards_queue_classifications() {
    let tmp = tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_chrono-pr"))
        .current_dir(tmp.path())
        .env("PATH", tmp.path())
        .args(["contribution-queue", "--repo", REPO, "--pr", "7"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stderr.is_empty());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["error"]["code"], "api_unavailable");
    assert_eq!(report["prs"], json!({"ready":[],"waiting":[]}));
    assert_eq!(report["issues"]["triage"], json!([]));
}

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn queue_never_consumes_valid_json_from_a_failed_command() {
    for (failure, message) in [
        (
            json!({"signal":"TERM"}),
            "GitHub GET failed: /user. gh terminated by signal 15.",
        ),
        (
            json!({"exit":9}),
            "GitHub GET failed: /user; check repository, Members/read:org, Actions, Checks and Administration read rights",
        ),
    ] {
        let mut step = failure;
        step["prefix"] = json!(["api", "--hostname"]);
        step["stdout"] = json!(fixture()["/user"].to_string());
        let (code, result, _) = replay(&["/user"], vec![step], true);
        assert_eq!(code, 2);
        assert_eq!(
            result["error"],
            json!({"code":"api_error","message":message})
        );
        assert_eq!(result["prs"], json!({"ready":[],"waiting":[]}));
        assert_eq!(result["issues"]["triage"], json!([]));
    }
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

#[cfg(all(feature = "test-gh", not(verus_keep_ghost)))]
#[test]
fn counted_pages_stop_at_the_first_invalid_observation() {
    let data = fixture();
    let checks = format!("{ROOT}/commits/{}/check-runs", "a".repeat(40));
    let pulls = format!("{ROOT}/pulls/7");
    let protection = format!("{ROOT}/branches/dev/protection");
    let rules = format!("{ROOT}/rules/branches/dev");
    let paths = [
        "/user",
        "/user/memberships/orgs/the-omega-institute",
        "/orgs/the-omega-institute/members",
        ROOT,
        &pulls,
        &protection,
        &rules,
        &checks,
        &checks,
    ];
    let first: Vec<_> = (0..100)
        .map(|id| json!({"id":id, "login":"same"}))
        .collect();
    // Page two repeats ID 0 under another login and also overruns the first count.
    let repeated = json!([{"id":0,"login":"other"},{"id":100}]);
    for (last, reason) in [
        (
            json!({"check_runs":repeated}),
            "List count missing or changed: ",
        ),
        (
            json!({"check_runs":repeated,"total_count":102}),
            "List count missing or changed: ",
        ),
        (
            json!({"check_runs":repeated,"total_count":101}),
            "Duplicate item while paginating ",
        ),
        (
            json!({"total_count":101,"check_runs":[{"id":null,"login":"x"},{"id":null,"login":"y"}]}),
            "Duplicate item while paginating ",
        ),
    ] {
        let mut steps: Vec<_> = paths[..7]
            .iter()
            .map(|path| json!({"prefix":["api","--hostname"],"stdout":data[*path].to_string()}))
            .collect();
        for response in [json!({"total_count":101,"check_runs":first}), last] {
            steps.push(json!({"prefix":["api","--hostname"],"stdout":response.to_string()}));
        }
        let (code, report, _) = replay(&paths, steps, true);
        assert_eq!(code, 2, "{report}");
        assert_eq!(report["status"], "error");
        assert_eq!(report["schema_version"], "contribution-queue.v1");
        assert_eq!(
            report["error"],
            json!({"code":"pagination_changed",
            "message":format!("{reason}{checks}; retry scan")})
        );
        assert_eq!(report["prs"], json!({"ready":[],"waiting":[]}));
        assert_eq!(report["issues"]["triage"], json!([]));
    }
}
