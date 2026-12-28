//! Wait for a GitHub Actions run and report the observed attempt and jobs.
#[cfg(verus_keep_ghost)]
use super::super::{
    PrSnapshot, matches_attempt, positive_id, same_text, sha_format, valid_sha_text,
    workflow_outcome, workflow_result,
};
#[cfg(not(verus_keep_ghost))]
use crate::verified_snapshot::{
    PrSnapshot, matches_attempt, positive_id, same_text, valid_sha_text, workflow_outcome,
};
#[cfg(not(verus_keep_ghost))]
use crate::{Client, branch};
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

/// Validate the attempt and its jobs on the same decoded run. A successful
/// read changes only the order of whole jobs, including their nested steps.
pub(crate) fn checked_jobs(
    id: u64, attempt: Option<u64>, url: &str, valid_branch: bool, mut run: Run,
) -> (out: Result<Run, &'static str>)
    ensures if id != run.database_id || run.workflow_database_id == 0 || run.attempt == 0 ||
        run.url@ != url@ || run.event@.len() == 0 || !valid_branch ||
        !sha_format(vstd::utf8::encode_utf8(run.head_sha@)) ||
        (attempt matches Some(n) && n != run.attempt) {
        out matches Err(e) && e@ == "GitHub returned a different or invalid workflow run"@
    } else {
        exists|ordered: Seq<Job>| {
            &&& ordered.len() == run.jobs.len()
            &&& #[trigger] ordered.to_multiset() == run.jobs@.to_multiset()
            &&& forall|i:int,j:int| #![trigger ordered[i], ordered[j]]
                0 <= i < j < ordered.len() ==> ordered[i].id() <= ordered[j].id()
            &&& if forall|i: int| 0 <= i < ordered.len() ==> #[trigger] ordered_at(ordered, i) {
                out matches Ok(v) && v.jobs@ == ordered && v == (Run { jobs: v.jobs, ..run })
            } else { out matches Err(e) && e@ == "invalid workflow job identity"@ }
        }
    },
{
    let valid = valid_run_header(id, run.database_id, run.workflow_database_id, run.attempt,
        &run.url, url, &run.event, valid_branch, &run.head_sha);
    if !valid || (match attempt { Some(n) => n != run.attempt, None => false }) {
        return Err("GitHub returned a different or invalid workflow run");
    }
    let key = |job: &Job| -> (id: u64)
        ensures id == job.id(),
    { job.database_id };
    run.jobs.as_mut_slice().sort_by_key(key);
    proof {
        assert forall|i:int,j:int| #![trigger run.jobs@[i], run.jobs@[j]]
            0 <= i < j < run.jobs.len() implies run.jobs@[i].id() <= run.jobs@[j].id() by {
            assert(key.ensures((&run.jobs@[i],),run.jobs@[i].id()));
            assert(key.ensures((&run.jobs@[j],),run.jobs@[j].id()));
        }
    }
    if !valid_job_ids(&run.jobs) { return Err("invalid workflow job identity"); }
    Ok(run)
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

/// A PR read supplies the branch and optional workflow pin as one snapshot.
/// The standalone command has no PR binding, even with an explicit head.
pub(crate) enum Target<'a,T> {
    Standalone(Option<&'a str>),
    PullRequest(&'a str,&'a PrSnapshot<T>),
}

pub(crate) fn binding<'a,T>(target: Target<'a,T>)
    -> (out: (Option<&'a str>,Option<&'a str>,Option<(u64,u64)>))
    ensures match target {
        Target::Standalone(head) => out == (head, None, None),
        Target::PullRequest(head, current) => out.0 == Some(head)
            && (out.1 matches Some(branch) && branch@ == current.branch@)
            && out.2 == current.run_pin,
    },
{
    match target {
        Target::Standalone(head) => (head,None,None),
        Target::PullRequest(head, current) => (Some(head),Some(current.branch.as_str()),current.run_pin),
    }
}

/// A wrong workflow/attempt cannot overwrite a previous observation. Once
/// admitted, retain the run even when the PR trigger or status is invalid.
pub(crate) struct Publication<'a> {
    pub run: Option<&'a Run>,
    pub observed: Option<&'a str>,
    pub outcome: Option<&'static str>,
    pub result: Result<&'static str, &'static str>,
}

pub(crate) fn record<'a>(pin: Option<(u64,u64)>, run: &'a Run,
    head: &str, pr: Option<&str>) -> (out: Publication<'a>)
    ensures
        if pin.is_some() && pin != Some((run.workflow_database_id,run.attempt)) {
            &&& out.run.is_none() && out.observed.is_none() && out.outcome.is_none()
            &&& out.result matches Err(e) && e@ == "selected Actions workflow or attempt changed"@
        } else {
            &&& out.run == Some(run)
            &&& if pr.is_none() { out.observed matches Some(h) && h@ == run.head_sha@ } else { out.observed.is_none() }
            &&& out.outcome == match (pr,out.result) { (None,Ok(label)) => Some(label), _ => None }
            &&& if pr matches Some(branch) && (run.event@ != "pull_request"@ ||
                    run.head_branch@ != branch@ || run.head_sha@ != head@) {
                out.result matches Err(e) && e@ == "Actions run does not match the pull request event, branch and head"@
            } else {
                exists|status:&str, conclusion:&str, sha:&str|
                    #[trigger] workflow_result(status, conclusion, sha, head, out.result)
                    && status@ == run.status@ && conclusion@ == run.conclusion@ && sha@ == run.head_sha@
            }
        },
{
    if !matches_attempt(pin, run.workflow_database_id, run.attempt) {
        return Publication { run: None, observed: None, outcome: None,
            result: Err("selected Actions workflow or attempt changed") };
    }
    let own = match standalone(&run.event, &run.head_branch, pr, &run.head_sha, head) {
        Err(e) => return Publication {
            run: Some(run), observed: None, outcome: None, result: Err(e),
        },
        Ok(own) => own,
    };
    let result = workflow_outcome(&run.status, &run.conclusion, &run.head_sha, head);
    Publication {
        run: Some(run),
        observed: if own { Some(run.head_sha.as_str()) } else { None },
        outcome: match result { Ok(label) if own => Some(label), _ => None },
        result,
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

#[cfg_attr(not(verus_keep_ghost), derive(Debug, Deserialize, Serialize))]
#[cfg_attr(not(verus_keep_ghost), serde(rename_all = "camelCase"))]
pub(crate) struct Run {
    pub database_id: u64,
    pub workflow_database_id: u64,
    pub attempt: u64,
    pub url: String,
    pub event: String,
    pub head_branch: String,
    pub head_sha: String,
    pub status: String,
    pub conclusion: String,
    pub jobs: Vec<Job>,
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 30cb93e1bcf62cd3c42a569cf4c2e624e94aa07864984e9a371372588471d35a Decode gh run view and supply the expected URL and branch parser verdict for the checked run.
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
    let run: Run = serde_json::from_value(raw).map_err(|e| format!("invalid workflow run: {e}"))?;
    let mut expected_url = format!(
        "https://github.com/{}/actions/runs/{id}",
        client.config.repository
    );
    if let Some(number) = attempt {
        expected_url.push_str(&format!("/attempts/{number}"));
    }
    checked_jobs(id, attempt, &expected_url, branch(&run.head_branch), run).map_err(str::to_owned)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary eab0955bae8a4f2ee56154ca7c921122e9bc9a7dc5e2bce0edc76675d2e0c3f9 Supply gh to observe_attempt and serialize only the fields admitted by record on each read.
pub(crate) fn watch(
    client: &mut Client,
    id: u64,
    target: Target<'_, serde_json::Value>,
) -> Result<(), String> {
    client.result["run_id"] = json!(id);
    let initial = read(client, id, None)?;
    let (expected, pr_branch, pin) = binding(target);
    let publish = |client: &mut Client, run: &Run, head: &str| {
        let receipt = record(pin, run, head, pr_branch);
        if let Some(admitted) = receipt.run {
            client.result["expected_head"] = json!(head);
            client.result["run"] = json!(admitted);
        }
        if let Some(observed) = receipt.observed {
            client.result["observed_head"] = json!(observed);
        }
        if let Some(label) = receipt.outcome {
            client.result["outcome"] = json!(label);
        }
        receipt.result.map_err(str::to_owned)
    };
    observe_attempt(
        client,
        id,
        initial.attempt,
        &initial.head_sha,
        expected,
        |client, head| {
            let result = publish(client, &initial, head);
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
            let result =
                read(client, run, attempt).and_then(|finished| publish(client, &finished, head));
            (client, result)
        },
    )
    .1
}
