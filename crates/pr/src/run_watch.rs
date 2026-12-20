//! Wait for a GitHub Actions run and report the observed attempt and jobs.
#[cfg(verus_keep_ghost)]
use super::super::{same_text, sha_format, valid_sha_text};
#[cfg(not(verus_keep_ghost))]
use crate::verified_snapshot::{same_text, valid_sha_text};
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
// verus-boundary 3330c5418faf8fe4ace5a4e5bd11befa96293cb5543a31680a825de12962fed1 Decode the Actions API response for valid_run_header and valid_job_ids.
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
    if !valid_run_header(
        id,
        run.database_id,
        run.workflow_database_id,
        run.attempt,
        &run.url,
        &expected_url,
        &run.event,
        branch(&run.head_branch),
        &run.head_sha,
    ) || attempt.is_some_and(|number| number != run.attempt)
    {
        return Err("GitHub returned a different or invalid workflow run".into());
    }
    run.jobs.sort_by_key(|job| job.database_id);
    if !valid_job_ids(&run.jobs) {
        return Err("invalid workflow job identity".into());
    }
    Ok(run)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary ab8fe1b2a97499bd82cba7f44a6de2f8d1679590eed0442deffdefb47511d141 Project matches_pr_run and workflow_outcome onto the JSON receipt.
fn record(
    client: &mut Client,
    run: &Run,
    head: &str,
    pr_branch: Option<&str>,
) -> Result<&'static str, String> {
    client.result["run"] = json!(run);
    if let Some(branch) = pr_branch {
        if !matches_pr_run(&run.event, &run.head_branch, branch, &run.head_sha, head) {
            return Err(
                "Actions run does not match the pull request event, branch and head".into(),
            );
        }
    } else {
        client.result["observed_head"] = json!(run.head_sha);
    }
    let outcome =
        verified_snapshot::workflow_outcome(&run.status, &run.conclusion, &run.head_sha, head)?;
    if pr_branch.is_none() {
        client.result["outcome"] = json!(outcome);
    }
    Ok(outcome)
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 532deffeacad94eb14212f46910ed818480c3a44fca795a79767bd503e791042 Invoke gh run watch and read back the completed attempt.
pub(crate) fn watch(
    client: &mut Client,
    id: u64,
    expected: Option<&str>,
    pr_branch: Option<&str>,
) -> Result<(), String> {
    client.result["run_id"] = json!(id);
    let initial = read(client, id, None)?;
    let head = expected.unwrap_or(&initial.head_sha);
    client.result["expected_head"] = json!(head);
    if record(client, &initial, head, pr_branch)? == "pending" {
        client.call(
            vec![
                "run".into(),
                "watch".into(),
                id.to_string(),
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
        )?;
        let finished = read(client, id, Some(initial.attempt))?;
        if record(client, &finished, head, pr_branch)? == "pending" {
            return Err("gh run watch ended before GitHub confirmed completion".into());
        }
    }
    Ok(())
}
