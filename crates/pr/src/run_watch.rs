//! Wait for a GitHub Actions run and report the observed attempt and jobs.
#[cfg(verus_keep_ghost)]
use super::super::{positive_id, same_text, sha_format, valid_sha_text};
#[cfg(not(verus_keep_ghost))]
use crate::verified_snapshot::{positive_id, same_text, valid_sha_text};
#[cfg(not(verus_keep_ghost))]
use crate::{Client, branch, verified_snapshot};
#[cfg(not(verus_keep_ghost))]
use serde::{Deserialize, Serialize};
#[cfg(not(verus_keep_ghost))]
use serde_json::json;
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg_attr(not(verus_keep_ghost), derive(Debug, Deserialize, Serialize))]
#[cfg_attr(not(verus_keep_ghost), serde(rename_all = "camelCase"))]
struct Step {
    number: u64,
    name: String,
    status: String,
    conclusion: String,
}

#[cfg_attr(not(verus_keep_ghost), derive(Debug, Deserialize, Serialize))]
#[cfg_attr(not(verus_keep_ghost), serde(rename_all = "camelCase"))]
pub(crate) struct Job {
    database_id: u64,
    name: String,
    status: String,
    conclusion: String,
    steps: Vec<Step>,
}

verus! {
fn matches_pr_run(event: &str, branch: &str, expected_branch: &str, head: &str, expected_head: &str)
    -> (valid: bool)
    ensures valid == (event@ == "pull_request"@ && branch@ == expected_branch@ && head@ == expected_head@),
{
    same_text(event, "pull_request") && same_text(branch, expected_branch) && same_text(head, expected_head)
}

impl Job {
    pub(crate) closed spec fn id(&self) -> u64 { self.database_id }
}

/// The native adapter supplies the existing Git branch parser's verdict.
pub(crate) fn valid_run_header(
    requested: u64, observed: u64, workflow: u64, attempt: u64, url: &str,
    expected_url: &str, event: &str, valid_branch: bool, head: &str,
) -> (valid: bool)
    ensures valid == (requested == observed && workflow != 0 && attempt != 0
        && url@ == expected_url@ && event@.len() != 0 && valid_branch && sha_format(head.spec_bytes())),
{
    requested == observed && workflow != 0 && attempt != 0
        && same_text(url, expected_url) && !event.is_empty()
        && valid_branch && valid_sha_text(head)
}

pub(crate) open spec fn ordered_at(jobs: Seq<Job>, i: int) -> bool
    recommends 0 <= i < jobs.len(),
{
    jobs[i].id() > (if i == 0 { 0 } else { jobs[i - 1].id() })
}

/// The caller sorts once. Every subsequent ID must exceed the previous one.
pub(crate) fn valid_job_ids(jobs: &[Job]) -> (valid: bool)
    ensures valid == (forall|i: int| 0 <= i < jobs.len() ==>
        #[trigger] ordered_at(jobs@, i)),
{
    let mut index = 0;
    let mut previous = 0;
    while index < jobs.len()
        invariant index <= jobs.len(),
            previous == (if index == 0 { 0 } else { jobs@[index-1].id() }),
            forall|i: int| 0 <= i < index ==> #[trigger] ordered_at(jobs@, i),
        decreases jobs.len() - index,
    {
        let id = jobs[index].database_id;
        if id <= previous {
            assert(!ordered_at(jobs@, index as int));
            return false;
        }
        assert(ordered_at(jobs@, index as int));
        previous = id;
        index += 1;
    }
    true
}

/// Rust supplies the bounded decimal conversion, including overflow. A leading
/// plus sign is accepted by u64::from_str but is not part of a run ID.
pub(crate) fn run_number(bytes: &[u8], parsed: Option<u64>) -> (out: Option<u64>)
    ensures out == if bytes.len() > 0
        && (forall|i: int| 0 <= i < bytes.len() ==> b'0' <= #[trigger] bytes@[i] <= b'9')
        && (parsed matches Some(n) && n > 0) { parsed } else { None },
{
    if bytes.is_empty() { return None; }
    let mut i = 0;
    while i < bytes.len()
        invariant i <= bytes.len(),
            forall|j: int| 0 <= j < i ==> b'0' <= #[trigger] bytes@[j] <= b'9',
        decreases bytes.len() - i,
    {
        if bytes[i] < b'0' || bytes[i] > b'9' { return None; }
        i += 1;
    }
    positive_id(parsed)
}

/// Reject the header and the requested attempt before inspecting any jobs.
/// The adapter owns the sort. Validate its entire result before publishing it.
fn checked_jobs<F: FnOnce(Vec<Job>) -> Vec<Job>>(
    header: bool, requested: Option<u64>, observed: u64, jobs: Vec<Job>, sort: F,
) -> (out: Result<Vec<Job>, &'static str>)
    requires sort.requires((jobs,)),
    ensures if !header || (requested matches Some(n) && n != observed) {
        out matches Err(e) && e@ == "GitHub returned a different or invalid workflow run"@
    } else {
        exists|ordered: Vec<Job>| #[trigger] sort.ensures((jobs,), ordered) &&
            if forall|i: int| 0 <= i < ordered.len() ==> #[trigger] ordered_at(ordered@, i) {
                out == Ok::<Vec<Job>, &'static str>(ordered)
            } else { out matches Err(e) && e@ == "invalid workflow job identity"@ }
    },
{
    if !header || (match requested { Some(n) => n != observed, None => false }) {
        return Err("GitHub returned a different or invalid workflow run");
    }
    let ordered = sort(jobs);
    assert(sort.ensures((jobs,), ordered));
    if !valid_job_ids(&ordered) { return Err("invalid workflow job identity"); }
    Ok(ordered)
}

/// Only a standalone watch owns the head and outcome of the command receipt.
/// A PR wait keeps its own snapshot and accepts only its matching trigger.
fn standalone(event: &str, branch: &str, pr: Option<&str>, sha: &str, expected: &str)
    -> (mode: Result<bool, &'static str>)
    ensures match pr {
        None => mode == Ok::<bool, &'static str>(true),
        Some(source) => if event@ == "pull_request"@ && branch@ == source@ && sha@ == expected@ {
            mode == Ok::<bool, &'static str>(false)
        } else { mode matches Err(e) &&
            e@ == "Actions run does not match the pull request event, branch and head"@ },
    },
{
    match pr {
        None => Ok(true),
        Some(source) => if matches_pr_run(event, branch, source, sha, expected) {
            Ok(false)
        } else {
            Err("Actions run does not match the pull request event, branch and head")
        },
    }
}

spec fn pinned_head<'a>(expected: Option<&'a str>, observed: &'a str) -> &'a str {
    match expected { Some(h) => h, None => observed }
}

/// The wait only wakes the reader. On success consume a second observation
/// of the first attempt, with the same run ID and expected commit.
#[verifier::prophetic]
spec fn after_first<'a, S, W, F>(state: S, run: u64, attempt: u64, head: &'a str,
    initial: Result<&'static str, String>, wait: W, read: F, out: (S, Result<(), String>)) -> bool
    where W: FnOnce(S, u64) -> (S, Result<(), String>),
          F: FnOnce(S, u64, Option<u64>, &'a str) -> (S, Result<&'static str, String>),
{
    match initial {
        Err(error) => out == (state, Err::<(), String>(error)),
        Ok(label) => if label@ != "pending"@ { out == (state, Ok::<(), String>(())) }
        else {
            exists|step: (S, Result<(), String>)| #[trigger] wait.ensures((state, run), step) &&
                match step.1 {
                    Err(error) => out == (step.0, Err::<(), String>(error)),
                    Ok(()) => exists|last: Result<&'static str, String>|
                        #[trigger] read.ensures((step.0, run, Some(attempt), head), (out.0, last)) &&
                        match last {
                            Err(error) => out.1 == Err::<(), String>(error),
                            Ok(value) => if value@ == "pending"@ {
                                out.1 matches Err(e) &&
                                    e@ == "gh run watch ended before GitHub confirmed completion"@
                            } else { out.1.is_ok() },
                        },
                }
        },
    }
}

fn observe_attempt<'a, S, C, W, F>(state: S, run: u64, attempt: u64, observed: &'a str,
    expected: Option<&'a str>, record: C, wait: W, read: F) -> (out: (S, Result<(), String>))
    where C: FnOnce(S, &'a str) -> (S, Result<&'static str, String>),
          W: FnOnce(S, u64) -> (S, Result<(), String>),
          F: FnOnce(S, u64, Option<u64>, &'a str) -> (S, Result<&'static str, String>),
    requires forall|h: &'a str| record.requires((state, h)),
        forall|s: S| wait.requires((s, run)),
        forall|s: S, h: &'a str| read.requires((s, run, Some(attempt), h)),
    ensures ({
        let head = pinned_head(expected, observed);
        exists|first: (S, Result<&'static str, String>)|
            #[trigger] record.ensures((state, head), first) &&
            after_first(first.0, run, attempt, head, first.1, wait, read, out)
    }),
{
    let head = match expected { Some(h) => h, None => observed };
    assert(head == pinned_head(expected, observed));
    let ghost start = state;
    let (state, result) = record(state, head);
    assert(record.ensures((start, head), (state, result)));
    let label = match result {
        Err(e) => return (state, Err(e)),
        Ok(label) => label,
    };
    if !same_text(label, "pending") { return (state, Ok(())); }
    let ghost first = state;
    let (state, wake) = wait(state, run);
    assert(wait.ensures((first, run), (state, wake)));
    if let Err(e) = wake { return (state, Err(e)); }
    let ghost next = state;
    let (state, last) = read(state, run, Some(attempt), head);
    assert(read.ensures((next, run, Some(attempt), head), (state, last)));
    match last {
        Err(e) => (state, Err(e)),
        Ok(value) => if same_text(value, "pending") {
            (state, Err("gh run watch ended before GitHub confirmed completion".to_owned()))
        } else { (state, Ok(())) },
    }
}
}

#[cfg(not(verus_keep_ghost))]
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    database_id: u64,
    workflow_database_id: u64,
    attempt: u64,
    url: String,
    event: String,
    head_branch: String,
    head_sha: String,
    status: String,
    conclusion: String,
    jobs: Vec<Job>,
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary cd43725f43220c30f2c810cbd18d734b25ef1f45237cd365f7a0b1d686781b0e Decode gh run view fields for valid_run_header and provide the job sort to checked_jobs.
fn read(client: &mut Client, id: u64, attempt: Option<u64>) -> Result<Run, String> {
    let mut args = vec![
        "run".into(),
        "view".into(),
        id.to_string(),
        "--repo".into(),
        client.config.repository.clone(),
        "--json".into(),
        "databaseId,workflowDatabaseId,attempt,url,event,headBranch,headSha,status,conclusion,jobs"
            .into(),
    ];
    if let Some(number) = attempt {
        args.extend(["--attempt".into(), number.to_string()]);
    }
    let raw = client.call(args, &[])?;
    let mut run: Run =
        serde_json::from_value(raw).map_err(|e| format!("invalid workflow run: {e}"))?;
    let mut expected_url = format!(
        "https://github.com/{}/actions/runs/{id}",
        client.config.repository
    );
    if let Some(number) = attempt {
        expected_url.push_str(&format!("/attempts/{number}"));
    }
    let valid = valid_run_header(
        id,
        run.database_id,
        run.workflow_database_id,
        run.attempt,
        &run.url,
        &expected_url,
        &run.event,
        branch(&run.head_branch),
        &run.head_sha,
    );
    run.jobs = checked_jobs(valid, attempt, run.attempt, run.jobs, |mut jobs| {
        jobs.sort_by_key(|job| job.database_id);
        jobs
    })?;
    Ok(run)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 9a2586d3505984f375f3a28234b5c9ec966b4a40076a3d4ce75db7d18ae32a59 Project standalone and workflow_outcome onto the CLI or PR receipt.
fn record(
    client: &mut Client,
    run: &Run,
    head: &str,
    pr_branch: Option<&str>,
) -> Result<&'static str, String> {
    client.result["run"] = json!(run);
    let own = standalone(&run.event, &run.head_branch, pr_branch, &run.head_sha, head)?;
    if own {
        client.result["observed_head"] = json!(run.head_sha);
    }
    let outcome =
        verified_snapshot::workflow_outcome(&run.status, &run.conclusion, &run.head_sha, head)?;
    if own {
        client.result["outcome"] = json!(outcome);
    }
    Ok(outcome)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary a36ca7eedb6ccfcf06d72d1b7f7dc43ed10e526914a02223fbb57bc953724b80 Supply the first gh observation, blocking wait and pinned readback to observe_attempt.
pub(crate) fn watch(
    client: &mut Client,
    id: u64,
    expected: Option<&str>,
    pr_branch: Option<&str>,
    pin: Option<(u64, u64)>,
) -> Result<(), String> {
    client.result["run_id"] = json!(id);
    let initial = read(client, id, None)?;
    if !verified_snapshot::matches_attempt(pin, initial.workflow_database_id, initial.attempt) {
        return Err("selected Actions workflow or attempt changed".into());
    }
    observe_attempt(
        client,
        id,
        initial.attempt,
        &initial.head_sha,
        expected,
        |client, head| {
            client.result["expected_head"] = json!(head);
            let result = record(client, &initial, head, pr_branch);
            (client, result)
        },
        |client, run| {
            let result = client
                .call(
                    vec![
                        "run".into(),
                        "watch".into(),
                        run.to_string(),
                        "--repo".into(),
                        client.config.repository.clone(),
                        "--interval".into(),
                        client
                            .config
                            .watch_interval_seconds
                            .unwrap_or(60)
                            .to_string(),
                        "--compact".into(),
                    ],
                    &[],
                )
                .map(|_| ());
            (client, result)
        },
        |client, run, attempt, head| {
            let result = read(client, run, attempt).and_then(|finished| {
                if !verified_snapshot::matches_attempt(
                    pin,
                    finished.workflow_database_id,
                    finished.attempt,
                ) {
                    return Err("selected Actions workflow or attempt changed".into());
                }
                record(client, &finished, head, pr_branch)
            });
            (client, result)
        },
    )
    .1
}
