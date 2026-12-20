//! Pull request check and snapshot outcome classification with a single Verus owner.
#![allow(unexpected_cfgs)]

#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::string::StringSliceAdditionalSpecFns;

#[cfg(verus_keep_ghost)]
#[path = "bin/development-check.rs"]
mod checkout_launcher;
#[cfg(verus_keep_ghost)]
#[path = "../../../.github/release/native/build.rs"]
mod extension_build;
#[cfg(verus_keep_ghost)]
#[path = "../../../.github/release/native/src/lib.rs"]
mod release;
#[cfg(verus_keep_ghost)]
#[path = "../../../.github/release/native/src/bin/build-release.rs"]
mod release_build;
#[cfg(verus_keep_ghost)]
#[path = "../../../.chrono-harness/setup_check_retention.rs"]
mod retention;

#[cfg(verus_keep_ghost)]
#[path = "reminders.rs"]
pub mod reminders;

#[cfg(verus_keep_ghost)]
#[path = "main.rs"]
mod publication;

#[cfg(verus_keep_ghost)]
#[path = "lib.rs"]
pub(crate) mod client;
#[cfg(not(verus_keep_ghost))]
pub use crate::{record_pr_observation, snapshot::pull_request_merged};
#[cfg(verus_keep_ghost)]
pub use client::{record_pr_observation, snapshot::pull_request_merged};

#[cfg(verus_keep_ghost)]
#[path = "gh_process.rs"]
mod gh_process;
#[cfg(verus_keep_ghost)]
#[path = "notification.rs"]
mod notification;
#[cfg(verus_keep_ghost)]
pub use self::{
    gh_process::{
        append_output,
        group::{confirmed_absent, observed_pidfd_event},
    },
    notification::{FramePart, frame_part, notification_timeout},
};
#[cfg(not(verus_keep_ghost))]
pub use crate::{
    gh_process::{
        append_output,
        group::{confirmed_absent, observed_pidfd_event},
    },
    notification::{FramePart, frame_part, notification_timeout},
};

#[cfg(not(verus_keep_ghost))]
pub use crate::contribution_queue::{
    evidence::{
        CheckSelection, queue_check_passed, queue_checks_supported, queue_rule_supported,
        select_check,
    },
    queue_refresh, queue_rejections,
    transport::queue_page_state,
};
#[cfg(verus_keep_ghost)]
pub use client::contribution_queue::{
    evidence::{
        CheckSelection, queue_check_passed, queue_checks_supported, queue_rule_supported,
        select_check,
    },
    queue_refresh, queue_rejections,
    transport::queue_page_state,
};

/// Bind the standard UTF-8 and whitespace observations to the creation policy.
#[cfg(not(verus_keep_ghost))]
// verus-boundary 5722265084d72ee43a6344857206d87c208405c85164ce85cdbc9a0712ba36f9 Apply Rust UTF-8 and whitespace decoding before creation_number.
pub fn decode_creation_receipt(stdout: &[u8], repository: &str) -> Result<u64, &'static str> {
    let url = std::str::from_utf8(stdout)
        .ok()
        .map(|text| text.trim().as_bytes());
    creation_number(url, repository.as_bytes())
}

verus! {



pub fn continuation(same_state: bool, same_head: bool, same_branch: bool, same_repo: bool,
    same_draft: bool, same_mergeability: bool, same_queue: bool) -> (result: Result<(), &'static str>)
    ensures
        result.is_ok() == (same_state && same_head && same_branch && same_repo && same_draft
            && same_mergeability && same_queue),
        (!same_state || !same_head || !same_branch || !same_repo)
            ==> result == Err("check continuation PR branch mismatch"),
{
    if !same_state || !same_head || !same_branch || !same_repo {
        Err("check continuation PR branch mismatch")
    } else if !same_draft || !same_mergeability || !same_queue {
        Err("check continuation PR merge eligibility changed")
    } else { Ok(()) }
}

pub fn config_limits(api: u64, watch: u64, interval: Option<u64>, bytes: usize) -> (ok: bool)
    ensures ok == (1 <= api <= 3600 && 1 <= watch <= 86400
        && (interval.is_none() || 60 <= interval.unwrap() <= 3600)
        && 4096 <= bytes <= 16777216),
{
    let frequency_ok = match interval { None => true, Some(n) => n >= 60 && n <= 3600 };
    api > 0 && api <= 3600 && watch > 0 && watch <= 86400
        && frequency_ok && bytes >= 4096 && bytes <= 16777216
}

pub fn valid_config(base: bool, gh: bool, app: bool, total: usize, unique: usize,
    valid_names: bool, limits: bool) -> (ok: bool)
    ensures ok == (base && gh && app && total > 0 && total == unique && valid_names && limits),
{ base && gh && app && total != 0 && unique == total && valid_names && limits }

pub enum Contribution { ExcludeOwner, RejectChanged, Inspect }

pub fn contribution(owner: bool, id: Option<u64>, requested: u64, same_author: bool)
    -> (decision: Contribution)
    ensures
        (decision == Contribution::ExcludeOwner) == owner,
        (decision == Contribution::Inspect) == (!owner && id == Some(requested) && same_author),
        (decision == Contribution::RejectChanged) == (!owner && (id != Some(requested) || !same_author)),
{
    if owner { Contribution::ExcludeOwner }
    else if id != Some(requested) || !same_author { Contribution::RejectChanged }
    else { Contribution::Inspect }
}

pub fn message_options(file: bool, title: bool, body: bool) -> (result: Result<(), &'static str>)
    ensures
        result.is_ok() == (if file { !title && !body } else { title && body }),
        !file && !title ==> result == Err("missing --title"),
        !file && title && !body ==> result == Err("missing --body-file"),
        file && (title || body) ==> result == Err("--message-file conflicts with --title and --body-file"),
{
    if file && (title || body) { Err("--message-file conflicts with --title and --body-file") }
    else if !file && !title { Err("missing --title") }
    else if !file && !body { Err("missing --body-file") }
    else { Ok(()) }
}

pub fn head_options(resolve: bool, supplied: bool) -> (read_sha: Result<bool, &'static str>)
    ensures
        read_sha.is_ok() == !(resolve && supplied),
        read_sha == (if !resolve { Ok(true) }
            else if supplied { Err("choose either --resolve-head or --head-sha") } else { Ok(false) }),
{
    if resolve && supplied { return Err("choose either --resolve-head or --head-sha"); }
    Ok(!resolve)
}

pub fn watch_run_options(receipt: bool, terminal: bool, interval: bool) -> (ok: bool)
    ensures ok == (!receipt && !terminal && !interval),
{ !(receipt || terminal || interval) }

pub enum NameKind { Login, Organization, Project, RepositoryPart }

pub open spec fn name_byte(kind: NameKind, i: int, b: u8) -> bool {
    48 <= b <= 57 || 65 <= b <= 90 || 97 <= b <= 122 ||
    ((i > 0 || kind == NameKind::Project) && (b == 45
        || (kind == NameKind::Login && (b == 91 || b == 93))
        || ((kind == NameKind::Project || kind == NameKind::RepositoryPart) && (b == 95 || b == 46))))
}

pub fn github_name(bytes: &[u8], kind: NameKind) -> (ok: bool)
    ensures ok == (bytes.len() > 0 && forall|i:int| 0 <= i < bytes.len() ==>
        name_byte(kind, i, #[trigger] bytes@[i])),
{
    if bytes.is_empty() { return false; }
    let mut i = 0;
    while i < bytes.len()
        invariant i <= bytes.len(),
            forall|j:int| 0 <= j < i ==> name_byte(kind, j, #[trigger] bytes@[j]),
        decreases bytes.len() - i,
    {
        let b = bytes[i];
        let letter_or_digit = (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122);
        let extra = match kind {
            NameKind::Login => b == 91 || b == 93,
            NameKind::Organization => false,
            NameKind::Project | NameKind::RepositoryPart => b == 95 || b == 46,
        };
        if !letter_or_digit && ((i == 0 && !matches!(kind, NameKind::Project)) || (b != 45 && !extra)) {
            assert(!name_byte(kind, i as int, bytes@[i as int]));
            return false;
        }
        i += 1;
    }
    true
}

pub fn valid_branch(nonempty: bool, reserved: bool, bad_edge: bool, bad_pair: bool,
    forbidden: bool, invalid_part: bool) -> (ok: bool)
    ensures ok == (nonempty && !reserved && !bad_edge && !bad_pair && !forbidden && !invalid_part),
{ nonempty && !(reserved || bad_edge || bad_pair || forbidden || invalid_part) }

pub fn merge_wakeup(same_repository: bool, same_number: bool, closed: bool,
    pinned: bool, synchronized: bool) -> (read: bool)
    ensures read == (same_repository && same_number && (closed || (pinned && synchronized))),
{ same_repository && same_number && (closed || (pinned && synchronized)) }

pub fn queue_pending(protected: bool, requested: bool, enabled: bool, empty: bool, open: bool,
    conflict: bool, decision: AutoMerge) -> (queue: bool)
    ensures queue == (protected && !requested && !enabled && !empty && open && !conflict
        && decision == AutoMerge::Queue),
{
    protected && open && !(requested || enabled || empty || conflict)
        && matches!(decision, AutoMerge::Queue)
}

pub enum ReceiptDetail { Green, LegacyDeadline, Stale, Closed, Conflict, Failure, Timeout }

pub fn receipt_detail(outcome: &str, expected: &str, head: &str, complete: bool,
    states: &[&str], deadline: bool, legacy: bool) -> (result: Result<ReceiptDetail, &'static str>)
    ensures
        (result == Ok(ReceiptDetail::Green)) == (outcome@ == "passed"@
            && expected@ == head@ && complete && states.len() > 0
            && forall|i: int| 0 <= i < states.len() ==> (#[trigger] states@[i])@ == "SUCCESS"@),
        head@ != expected@ ==> result == (if deadline && legacy { Ok(ReceiptDetail::LegacyDeadline) }
            else if outcome@ == "stale"@ { Ok(ReceiptDetail::Stale) } else { Err("head mismatch") }),
        head@ == expected@ && outcome@ != "passed"@ ==> result == (
            if outcome@ == "closed"@ { Ok(ReceiptDetail::Closed) }
            else if outcome@ == "conflict"@ { Ok(ReceiptDetail::Conflict) }
            else if complete && outcome@ == "failed"@ { Ok(ReceiptDetail::Failure) }
            else if complete && outcome@ == "timeout"@ { Ok(ReceiptDetail::Timeout) }
            else { Err("incomplete terminal evidence") }),
        head@ == expected@ && outcome@ == "passed"@ && result != Ok(ReceiptDetail::Green)
            ==> result.is_err(),
{
    if watch_green(outcome, expected, head, complete, states) { return Ok(ReceiptDetail::Green); }
    if !same_text(head, expected) {
        if deadline && legacy { return Ok(ReceiptDetail::LegacyDeadline); }
        if same_text(outcome, "stale") { return Ok(ReceiptDetail::Stale); }
        return Err("head mismatch");
    }
    if same_text(outcome, "passed") { return Err("incomplete terminal evidence"); }
    if same_text(outcome, "closed") { Ok(ReceiptDetail::Closed) }
    else if same_text(outcome, "conflict") { Ok(ReceiptDetail::Conflict) }
    else if complete && same_text(outcome, "failed") { Ok(ReceiptDetail::Failure) }
    else if complete && same_text(outcome, "timeout") { Ok(ReceiptDetail::Timeout) }
    else { Err("incomplete terminal evidence") }
}

pub fn confirmed_requirements(unchanged: bool, expired: bool) -> (ok: bool)
    ensures ok == (unchanged && !expired),
{ unchanged && !expired }

pub fn request_after_green(requested: bool, open: bool, ready: bool, queued: bool) -> (send: bool)
    ensures send == (requested && open && ready && !queued),
{ requested && open && ready && !queued }

pub fn queue_receipt(same_pr: bool, same_head: bool, enabled: bool) -> (ok: bool)
    ensures ok == (same_pr && same_head && enabled),
{ same_pr && same_head && enabled }

pub fn merge_state(state: &str, merged: bool) -> (label: Option<&'static str>)
    ensures label == (if state@ == "open"@ && !merged { Some("OPEN") }
        else if state@ == "closed"@ { Some(if merged { "MERGED" } else { "CLOSED" }) }
        else { None }),
{
    if !merged && same_text(state, "open") { Some("OPEN") }
    else if same_text(state, "closed") { Some(if merged { "MERGED" } else { "CLOSED" }) }
    else { None }
}

/// Only a successfully completed gh invocation supplies bytes for an operation response.
pub enum CommandReply<E> {
    TransportFailure(E),
    Signal(i32),
    MissingStatus,
    Nonzero(u32),
    CreationUrl,
    Json,
}

pub fn command_reply<E>(failure: Option<E>, code: Option<u32>, signal: Option<i32>, creating: bool)
    -> (reply: CommandReply<E>)
    ensures reply == (match failure {
        Some(error) => CommandReply::TransportFailure(error),
        None => match code {
            Some(0) => if creating { CommandReply::CreationUrl } else { CommandReply::Json },
            Some(code) => CommandReply::Nonzero(code),
            None => match signal {
                Some(signal) => CommandReply::Signal(signal),
                None => CommandReply::MissingStatus,
            },
        },
    }),
{
    match failure {
        Some(error) => CommandReply::TransportFailure(error),
        None => match code {
            Some(0) => if creating { CommandReply::CreationUrl } else { CommandReply::Json },
            Some(code) => CommandReply::Nonzero(code),
            None => match signal {
                Some(signal) => CommandReply::Signal(signal),
                None => CommandReply::MissingStatus,
            },
        },
    }
}

/// Classify one valid run observation for the requested commit.
pub fn run_watch_outcome(stale: bool, completed: bool, success: bool) -> (out: &'static str)
    ensures out@ == (if stale { "stale"@ } else if completed {
        if success { "passed"@ } else { "failed"@ }
    } else { "pending"@ }),
{
    if stale { "stale" } else if completed {
        if success { "passed" } else { "failed" }
    } else { "pending" }
}

pub open spec fn completed_conclusion(text: Seq<char>) -> bool {
    text == "success"@ || text == "failure"@ || text == "cancelled"@ ||
    text == "timed_out"@ || text == "action_required"@ || text == "neutral"@ ||
    text == "skipped"@ || text == "stale"@ || text == "startup_failure"@
}

pub open spec fn pending_run_status(text: Seq<char>) -> bool {
    text == "queued"@ || text == "requested"@ || text == "pending"@ ||
    text == "waiting"@ || text == "in_progress"@
}

/// Validate the provider's observation before reporting its outcome.
pub fn workflow_outcome(status: &str, conclusion: &str, head: &str, expected: &str)
    -> (out: Result<&'static str, &'static str>)
    ensures
        match out {
            Err(error) => if status@ == "completed"@ {
                !completed_conclusion(conclusion@) && error@ == "unknown completed workflow conclusion"@
            } else {
                (!pending_run_status(status@) || conclusion@ != ""@) &&
                    error@ == "unknown or inconsistent workflow status"@
            },
            Ok(value) => {
                (if status@ == "completed"@ { completed_conclusion(conclusion@) }
                 else { pending_run_status(status@) && conclusion@ == ""@ }) &&
                value@ == (if head@ != expected@ { "stale"@ } else if status@ == "completed"@ {
                    if conclusion@ == "success"@ { "passed"@ } else { "failed"@ }
                } else { "pending"@ })
            },
        },
{
    let completed = same_text(status, "completed");
    if completed {
        if !(same_text(conclusion, "success") || same_text(conclusion, "failure") ||
            same_text(conclusion, "cancelled") || same_text(conclusion, "timed_out") ||
            same_text(conclusion, "action_required") || same_text(conclusion, "neutral") ||
            same_text(conclusion, "skipped") || same_text(conclusion, "stale") ||
            same_text(conclusion, "startup_failure")) {
            return Err("unknown completed workflow conclusion");
        }
    } else if !(same_text(status, "queued") || same_text(status, "requested") ||
        same_text(status, "pending") || same_text(status, "waiting") || same_text(status, "in_progress"))
        || !same_text(conclusion, "") {
        return Err("unknown or inconsistent workflow status");
    }
    Ok(run_watch_outcome(!same_text(head, expected), completed, same_text(conclusion, "success")))
}

/// GitHub GraphQL expects a positive signed 32-bit PR number.
pub fn valid_pr_number(number: u64) -> (valid: bool)
    ensures valid == (1 <= number <= 2147483647),
{
    number > 0 && number <= i32::MAX as u64
}

pub const MAX_PR_NUMBER: u64 = i32::MAX as u64;
pub const INVALID_PR_NUMBER: u64 = MAX_PR_NUMBER + 1;
pub const GITHUB_URL: [u8; 19] = [
    'h' as u8, 't' as u8, 't' as u8, 'p' as u8, 's' as u8, ':' as u8, '/' as u8,
    '/' as u8, 'g' as u8, 'i' as u8, 't' as u8, 'h' as u8, 'u' as u8, 'b' as u8,
    '.' as u8, 'c' as u8, 'o' as u8, 'm' as u8, '/' as u8,
];
pub const PULL_PATH: [u8; 6] = ['/' as u8, 'p' as u8, 'u' as u8, 'l' as u8, 'l' as u8, '/' as u8];

pub open spec fn pr_decimal(text: Seq<u8>) -> u64
    decreases text.len(),
{
    if text.len() == 0 {
        0
    } else {
        let prior = pr_decimal(text.drop_last());
        let byte = text.last();
        let number = prior * 10 + (byte as int - 48);
        if 48 <= byte <= 57 && number <= MAX_PR_NUMBER {
            number as u64
        } else {
            INVALID_PR_NUMBER
        }
    }
}

pub fn parse_pr_number(bytes: &[u8], start: usize) -> (number: Option<u64>)
    requires start <= bytes@.len(),
    ensures ({
        let value = pr_decimal(bytes@.skip(start as int));
        number == if 1 <= value <= MAX_PR_NUMBER { Some(value) } else { None }
    }),
{
    let mut index = start;
    let mut number = 0;
    proof {
        assert(bytes@.subrange(start as int, start as int) =~= Seq::<u8>::empty());
    }
    while index < bytes.len()
        invariant
            start <= index <= bytes@.len(),
            number <= INVALID_PR_NUMBER,
            number == pr_decimal(bytes@.subrange(start as int, index as int)),
        decreases bytes.len() - index,
    {
        let byte = bytes[index];
        if 48 <= byte && byte <= 57 {
            let next = number * 10 + u64::from(byte - 48);
            number = if next <= MAX_PR_NUMBER { next } else { INVALID_PR_NUMBER };
        } else {
            number = INVALID_PR_NUMBER;
        }
        proof {
            let prefix = bytes@.subrange(start as int, (index + 1) as int);
            assert(prefix.drop_last() =~= bytes@.subrange(start as int, index as int));
            assert(prefix.last() == bytes@[index as int]);
            reveal_with_fuel(pr_decimal, 2);
        }
        index += 1;
    }
    proof {
        assert(bytes@.subrange(start as int, index as int) =~= bytes@.skip(start as int));
    }
    if valid_pr_number(number) { Some(number) } else { None }
}

pub open spec fn prefix_at(bytes: Seq<u8>, offset: int, prefix: Seq<u8>) -> bool {
    0 <= offset && offset + prefix.len() <= bytes.len()
        && bytes.subrange(offset, offset + prefix.len()) =~= prefix
}

fn has_prefix_at(bytes: &[u8], offset: usize, prefix: &[u8]) -> (matches: bool)
    requires offset <= bytes@.len(),
    ensures matches == prefix_at(bytes@, offset as int, prefix@),
{
    let length = bytes.len();
    if prefix.len() > length - offset {
        return false;
    }
    let mut index = 0;
    while index < prefix.len()
        invariant
            offset + prefix@.len() <= length == bytes@.len(),
            index <= prefix@.len(),
            forall|i: int| 0 <= i < index ==> #[trigger] prefix@[i] == bytes@[offset + i],
        decreases prefix.len() - index,
    {
        if prefix[index] != bytes[offset + index] {
            return false;
        }
        index += 1;
    }
    assert(bytes@.subrange(offset as int, offset + prefix@.len()) =~= prefix@);
    true
}

pub open spec fn creation_number_spec(url: Seq<u8>, repository: Seq<u8>) -> Option<u64> {
    let host_end = GITHUB_URL@.len() as int;
    let repo_end = host_end + repository.len();
    let number_start = repo_end + PULL_PATH@.len();
    let value = pr_decimal(url.skip(number_start));
    if prefix_at(url, 0, GITHUB_URL@) && prefix_at(url, host_end, repository)
        && prefix_at(url, repo_end, PULL_PATH@) && 1 <= value <= MAX_PR_NUMBER
    {
        Some(value)
    } else {
        None
    }
}

/// The adapter supplies the decoded and whitespace-trimmed stdout, or None for invalid UTF-8.
pub fn creation_number(url: Option<&[u8]>, repository: &[u8])
    -> (number: Result<u64, &'static str>)
    ensures number == match url {
        None => Err("non-UTF-8 creation output"),
        Some(bytes) => match creation_number_spec(bytes@, repository@) {
            Some(number) => Ok(number),
            None => Err("creation returned an invalid PR URL; query existing PR before retrying"),
        },
    },
{
    let Some(url) = url else {
        return Err("non-UTF-8 creation output");
    };
    let invalid = "creation returned an invalid PR URL; query existing PR before retrying";
    if !has_prefix_at(url, 0, &GITHUB_URL) || !has_prefix_at(url, GITHUB_URL.len(), repository) {
        return Err(invalid);
    }
    let length = url.len();
    assert(GITHUB_URL@.len() + repository@.len() <= length);
    let repo_end = GITHUB_URL.len() + repository.len();
    if !has_prefix_at(url, repo_end, &PULL_PATH) {
        return Err(invalid);
    }
    assert(repo_end + PULL_PATH@.len() <= length);
    match parse_pr_number(url, repo_end + PULL_PATH.len()) {
        Some(number) => Ok(number),
        None => Err(invalid),
    }
}

pub enum OpenCandidate {
    Create,
    Reuse(u64),
}

pub fn open_candidate(count: usize, first_number: Option<u64>)
    -> (choice: Result<OpenCandidate, &'static str>)
    ensures
        match choice {
            Ok(OpenCandidate::Create) => count == 0,
            Ok(OpenCandidate::Reuse(n)) => count == 1 && first_number == Some(n) && 1 <= n <= 2147483647,
            Err(error) => if count > 1 {
                error@ == "ambiguous existing PRs; no creation attempted"@
            } else {
                count == 1 && !(exists|n: u64| first_number == Some(n) && 1 <= n <= 2147483647)
                    && error@ == "invalid existing PR number"@
            },
        },
{
    if count == 0 {
        Ok(OpenCandidate::Create)
    } else if count > 1 {
        Err("ambiguous existing PRs; no creation attempted")
    } else {
        match first_number {
            Some(number) if valid_pr_number(number) => Ok(OpenCandidate::Reuse(number)),
            _ => Err("invalid existing PR number"),
        }
    }
}

/// A qualified source selects only its owner's requested branch from the base repository list.
pub fn matching_head(owner: &str, requested_owner: &str, branch: &str, requested_branch: &str)
    -> (same: bool)
    ensures same == (owner@ == requested_owner@ && branch@ == requested_branch@),
{
    same_text(owner, requested_owner) && same_text(branch, requested_branch)
}

/// Caller has accepted the open PR readback for the requested source identity.
pub enum AutoMerge {
    Skip,
    Stale,
    Preserve,
    Queue,
    Request,
}

pub fn open_auto_merge(requested: bool, requested_draft: bool, observed_draft: bool,
    requested_head: &str, live_head: &str, pr_head: &str, outcome: &str) -> (action: AutoMerge)
    ensures action == (if !requested || requested_draft || observed_draft { AutoMerge::Skip }
        else if requested_head@ != live_head@ || requested_head@ != pr_head@ { AutoMerge::Stale }
        else if outcome@ == "passed"@ { AutoMerge::Request }
        else if outcome@ == "pending"@ { AutoMerge::Queue }
        else { AutoMerge::Preserve }),
{
    if !requested || requested_draft || observed_draft {
        AutoMerge::Skip
    } else if !same_text(requested_head, live_head) || !same_text(requested_head, pr_head) {
        AutoMerge::Stale
    } else if same_text(outcome, "passed") {
        AutoMerge::Request
    } else if same_text(outcome, "pending") {
        AutoMerge::Queue
    } else {
        AutoMerge::Preserve
    }
}

/// True publishes opened/existing. False preserves the terminal or stale snapshot.
pub fn accept_open_readback(branch: &str, requested_branch: &str, repo: &str, requested_repo: &str,
    outcome: &str, state: &str, requested_draft: bool, draft: bool)
    -> (decision: Result<bool, &'static str>)
    ensures
        match decision {
            Ok(accept) => branch@ == requested_branch@ && repo@ == requested_repo@ &&
                if outcome@ == "stale"@ || outcome@ == "closed"@ || outcome@ == "conflict"@ { !accept }
                else { accept && state@ == "OPEN"@ && (!requested_draft || draft) },
            Err(message) => if branch@ != requested_branch@ || repo@ != requested_repo@ {
                message@ == "PR head branch mismatch"@
            } else {
                outcome@ != "stale"@ && outcome@ != "closed"@ && outcome@ != "conflict"@ &&
                if state@ != "OPEN"@ {
                    message@ == "PR merged during open; creation result is no longer open"@
                } else {
                    requested_draft && !draft &&
                    message@ == "requested draft state not present; existing PR was preserved"@
                }
            },
        },
{
    if !same_text(branch, requested_branch) || !same_text(repo, requested_repo) {
        Err("PR head branch mismatch")
    } else if same_text(outcome, "stale") || same_text(outcome, "closed") || same_text(outcome, "conflict") {
        Ok(false)
    } else if !pull_request_open(state) {
        Err("PR merged during open; creation result is no longer open")
    } else if requested_draft && !draft {
        Err("requested draft state not present; existing PR was preserved")
    } else {
        Ok(true)
    }
}

/// An already failed or conflicting PR takes precedence over base movement.
pub fn report_base_change(state: &str, previous_head: &str, next_head: &str,
    previous_base: &str, next_base: &str, outcome: &str) -> (changed: bool)
    ensures changed == (state@ == "OPEN"@ && previous_head@ == next_head@ && previous_base@ != next_base@
                        && outcome@ != "conflict"@ && outcome@ != "failed"@),
{
    same_text(state, "OPEN") && same_text(previous_head, next_head) && !same_text(previous_base, next_base)
        && !same_text(outcome, "conflict") && !same_text(outcome, "failed")
}

/// An open pull request remains pending until GitHub reports its merge.
pub fn merge_observation(stale: bool, open: bool, merged: bool) -> (outcome: &'static str)
    ensures outcome@ == (if stale { "stale"@ } else if open { "pending"@ }
        else if merged { "passed"@ } else { "closed"@ }),
{
    if stale { "stale" } else if open { "pending" } else if merged { "passed" } else { "closed" }
}

/// The caller validates the PR identity, merge SHA and GitHub default branch first.
pub fn sync_after_merge(outcome: &str, base: &str, default: &str, host_repo: bool, ci: bool)
    -> (sync: bool)
    ensures sync == (outcome@ == "passed"@ && base@ == default@ && host_repo && !ci),
{
    same_text(outcome, "passed") && same_text(base, default) && host_repo && !ci
}

pub fn outcome_exit(outcome: &str) -> (code: u8)
    ensures code == (if outcome@ == "opened"@ || outcome@ == "existing"@ || outcome@ == "passed"@ { 0u8 }
        else if outcome@ == "failed"@ || outcome@ == "closed"@ || outcome@ == "conflict"@ { 1 }
        else if outcome@ == "pending"@ || outcome@ == "changed"@ { 3 }
        else if outcome@ == "stale"@ { 4 } else { 2 }),
{
    if same_text(outcome, "opened") || same_text(outcome, "existing") || same_text(outcome, "passed") { 0 }
    else if same_text(outcome, "failed") || same_text(outcome, "closed") || same_text(outcome, "conflict") { 1 }
    else if same_text(outcome, "pending") || same_text(outcome, "changed") { 3 }
    else if same_text(outcome, "stale") { 4 } else { 2 }
}

/// SQLite supplies signed Unix seconds for the observed creation time.
pub fn reminder_deadline(created: i64) -> (deadline: Option<i64>)
    ensures match deadline {
        Some(value) => value as int == created as int + 30 * 24 * 60 * 60,
        None => created as int + 30 * 24 * 60 * 60 > i64::MAX,
    }
{
    created.checked_add(30 * 24 * 60 * 60)
}

pub fn reminder_expired(deadline: i64, now: i64) -> (expired: bool)
    ensures expired == (deadline <= now),
{
    deadline <= now
}

// The pinned verifier specifies standard String equality on character sequences.
pub(crate) fn same_text(left: &str, right: &str) -> (same: bool)
    ensures same <==> left@ == right@,
{
    left.to_string() == right.to_string()
}

#[cfg_attr(not(verus_keep_ghost), derive(Clone, Copy, Debug, PartialEq, Eq))]
pub enum CheckClass {
    Passed,
    Pending,
    Failed,
    Unknown,
}

#[cfg_attr(not(verus_keep_ghost), derive(Clone, Copy, Debug, PartialEq, Eq))]
pub enum SnapshotOutcome {
    Stale,
    Closed,
    Failed,
    Pending,
    Passed,
    Unknown,
}

pub open spec fn check_class_spec(state: Seq<char>) -> CheckClass {
    if state == "SUCCESS"@ {
        CheckClass::Passed
    } else if state == "MISSING"@ || state == "QUEUED"@
        || state == "IN_PROGRESS"@ || state == "WAITING"@
        || state == "REQUESTED"@ || state == "PENDING"@ || state == "EXPECTED"@ {
        CheckClass::Pending
    } else if state == "FAILURE"@ || state == "ERROR"@
        || state == "CANCELLED"@ || state == "TIMED_OUT"@
        || state == "ACTION_REQUIRED"@ || state == "STARTUP_FAILURE"@
        || state == "STALE"@ || state == "NEUTRAL"@ || state == "SKIPPED"@ {
        CheckClass::Failed
    } else {
        CheckClass::Unknown
    }
}

pub fn classify_check(state: &str) -> (class: CheckClass)
    ensures class == check_class_spec(state@),
{
    if same_text(state, "SUCCESS") {
        CheckClass::Passed
    } else if same_text(state, "MISSING")
        || same_text(state, "QUEUED")
        || same_text(state, "IN_PROGRESS")
        || same_text(state, "WAITING")
        || same_text(state, "REQUESTED")
        || same_text(state, "PENDING")
        || same_text(state, "EXPECTED") {
        CheckClass::Pending
    } else if same_text(state, "FAILURE")
        || same_text(state, "ERROR")
        || same_text(state, "CANCELLED")
        || same_text(state, "TIMED_OUT")
        || same_text(state, "ACTION_REQUIRED")
        || same_text(state, "STARTUP_FAILURE")
        || same_text(state, "STALE")
        || same_text(state, "NEUTRAL")
        || same_text(state, "SKIPPED") {
        CheckClass::Failed
    } else {
        CheckClass::Unknown
    }
}

pub fn check_class_label(class: CheckClass) -> (label: &'static str)
    ensures label@ == match class {
        CheckClass::Passed => "passed"@,
        CheckClass::Pending => "pending"@,
        CheckClass::Failed => "failed"@,
        CheckClass::Unknown => "unknown"@,
    },
{
    match class {
        CheckClass::Passed => "passed",
        CheckClass::Pending => "pending",
        CheckClass::Failed => "failed",
        CheckClass::Unknown => "unknown",
    }
}

/// PR 快照只接受 provider 返回的完整小写 40 位提交 SHA。
#[verifier::inline]
pub open spec fn sha_byte(byte: u8) -> bool {
    48 <= byte <= 57 || 97 <= byte <= 102
}

pub open spec fn sha_format(bytes: Seq<u8>) -> bool {
    bytes.len() == 40
        && forall|i: int| 0 <= i < bytes.len() ==> sha_byte(#[trigger] bytes[i])
}

pub fn valid_sha(bytes: &[u8]) -> (valid: bool)
    ensures valid == sha_format(bytes@),
{
    if bytes.len() != 40 {
        return false;
    }
    let mut i = 0;
    while i < bytes.len()
        invariant
            0 <= i <= bytes.len(),
            bytes.len() == 40,
            forall|j: int| 0 <= j < i ==> sha_byte(#[trigger] bytes[j]),
        decreases bytes.len() - i,
    {
        let byte = bytes[i];
        if !((48 <= byte && byte <= 57) || (97 <= byte && byte <= 102)) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn valid_sha_text(text: &str) -> (valid: bool)
    ensures valid == sha_format(text.spec_bytes()),
{
    valid_sha(text.as_bytes())
}

pub open spec fn pr_state_spec(state: Seq<char>) -> bool {
    state == "OPEN"@ || state == "CLOSED"@ || state == "MERGED"@
}

pub fn valid_pr_state(state: &str) -> (valid: bool)
    ensures valid == pr_state_spec(state@),
{
    same_text(state, "OPEN")
        || same_text(state, "CLOSED")
        || same_text(state, "MERGED")
}

/// GitHub may retain the PR's recorded base after the branch moves. Open PRs
/// use the live refs, and terminal PRs retain their recorded OIDs.
pub fn snapshot_branch_oids<'a>(
    state: &str, pr_base: &'a str, pr_head: &'a str,
    live_base: Option<&'a str>, live_head: Option<&'a str>,
) -> (selected: Result<(&'a str, &'a str), &'static str>)
    ensures match selected {
        Ok((base, head)) => if state@ == "OPEN"@ {
            live_base == Some(base) && live_head == Some(head)
                && sha_format(base.spec_bytes()) && sha_format(head.spec_bytes())
        } else { base == pr_base && head == pr_head },
        Err(error) => state@ == "OPEN"@ && match (live_base, live_head) {
            (None, _) => error@ == "invalid remote field /baseRef/target/oid"@,
            (Some(_), None) => error@ == "invalid remote field /headRef/target/oid"@,
            (Some(base), Some(head)) => error@ == "invalid live branch SHA"@
                && (!sha_format(base.spec_bytes()) || !sha_format(head.spec_bytes())),
        },
    },
{
    if !pull_request_open(state) {
        return Ok((pr_base, pr_head));
    }
    let base = match live_base {
        Some(base) => base,
        None => return Err("invalid remote field /baseRef/target/oid"),
    };
    let head = match live_head {
        Some(head) => head,
        None => return Err("invalid remote field /headRef/target/oid"),
    };
    if !valid_sha_text(base) || !valid_sha_text(head) {
        return Err("invalid live branch SHA");
    }
    Ok((base, head))
}

pub open spec fn snapshot_outcome_spec(
    stale: bool, closed: bool, failed: bool, pending: bool,
) -> SnapshotOutcome {
    if stale {
        SnapshotOutcome::Stale
    } else if closed {
        SnapshotOutcome::Closed
    } else if failed {
        SnapshotOutcome::Failed
    } else if pending {
        SnapshotOutcome::Pending
    } else {
        SnapshotOutcome::Passed
    }
}

pub fn refresh_app_token(creating: bool, has_repository_token: bool) -> (refresh: bool)
    ensures refresh == (creating || has_repository_token),
{
    creating || has_repository_token
}

pub fn opened_or_existing(outcome: &str) -> (accepted: bool)
    ensures accepted == (outcome@ == "opened"@ || outcome@ == "existing"@),
{
    same_text(outcome, "opened") || same_text(outcome, "existing")
}

pub fn open_expected_head<'a>(requested: Option<&'a str>, remote: &'a str) -> (head: &'a str)
    ensures match requested { Some(sha) => head@ == sha@, None => head@ == remote@ },
{
    match requested { Some(sha) => sha, None => remote }
}

pub fn observed_head_is_stale(observed: &str, expected: &str) -> (stale: bool)
    ensures stale == (observed@ != expected@),
{ !same_text(observed, expected) }

pub fn status_base<'a>(configured: &'a str, requested: Option<&'a str>) -> (base: &'a str)
    ensures base@ == (match requested { Some(target) => target@, None => configured@ }),
{
    match requested {
        Some(target) => target,
        None => configured,
    }
}

pub fn pull_request_closed(state: &str) -> (closed: bool)
    ensures closed == (state@ == "CLOSED"@),
{ same_text(state, "CLOSED") }

pub fn pull_request_open(state: &str) -> (open: bool)
    ensures open == (state@ == "OPEN"@),
{ same_text(state, "OPEN") }

pub fn open_conflict(state: &str, mergeable: &str, allow_conflict: bool) -> (conflict: bool)
    ensures conflict == (!allow_conflict && state@ == "OPEN"@ && mergeable@ == "CONFLICTING"@),
{
    !allow_conflict && same_text(state, "OPEN") && same_text(mergeable, "CONFLICTING")
}

/// The two registered endpoints of one pending pull request.
pub struct WatchedBranch<'a> {
    pub repository: &'a str,
    pub branch: &'a str,
    pub oid: &'a str,
}

impl<'a> WatchedBranch<'a> {
    pub open spec fn named(self, repository: &str, branch: &str) -> bool {
        self.repository@ == repository@ && self.branch@ == branch@
    }

    fn matches(&self, repository: &str, branch: &str) -> (yes: bool)
        ensures yes == self.named(repository, branch),
    {
        same_text(self.repository, repository) && same_text(self.branch, branch)
    }
}

pub open spec fn advances_tip(tip: &str, before: &str, after: &str) -> bool {
    tip@ == before@ && before@ != after@ && sha_format(after.spec_bytes())
}

fn tip_changed(tip: &str, before: &str, after: &str) -> (changed: bool)
    ensures changed == advances_tip(tip, before, after),
{
    same_text(tip, before) && !same_text(before, after) && valid_sha_text(after)
}

pub enum PushedBranch { Head, Base }

pub fn pushed_branch(
    head: &WatchedBranch, base: &WatchedBranch, repository: &str, branch: &str,
    before: &str, after: &str,
) -> (role: Option<PushedBranch>)
    ensures
        (role matches Some(PushedBranch::Head)) ==
            (head.named(repository, branch) && advances_tip(head.oid, before, after)),
        (role matches Some(PushedBranch::Base)) ==
            (!head.named(repository, branch) && base.named(repository, branch)
             && advances_tip(base.oid, before, after)),
{
    if head.matches(repository, branch) {
        if tip_changed(head.oid, before, after) { Some(PushedBranch::Head) } else { None }
    } else if base.matches(repository, branch) && tip_changed(base.oid, before, after) {
        Some(PushedBranch::Base)
    } else {
        None
    }
}

pub fn synchronized_head(
    number: u64, actual_number: u64, head: &WatchedBranch, base: &WatchedBranch,
    head_repository: &str, head_branch: &str, base_repository: &str, base_branch: &str,
    before: &str, after: &str, actual_head: &str,
) -> (accepted: bool)
    ensures accepted == (number == actual_number && head.named(head_repository, head_branch)
        && base.named(base_repository, base_branch) && advances_tip(head.oid, before, after)
        && actual_head@ == after@),
{
    number == actual_number && head.matches(head_repository, head_branch)
        && base.matches(base_repository, base_branch) && tip_changed(head.oid, before, after)
        && same_text(actual_head, after)
}

pub fn notification_belongs(no_associations: bool, matching_pr: bool, matching_suite: bool) -> (accepted: bool)
    ensures accepted == (if no_associations { matching_suite } else { matching_pr }),
{
    if no_associations { matching_suite } else { matching_pr }
}

pub enum PrNotice { Push, WorkflowCompleted, Synchronized, Closed, Ignored }

pub fn pr_notice(has_branch_ref: bool, repo: &str, expected_repo: &str, action: &str)
    -> (kind: PrNotice)
    ensures kind == (
        if has_branch_ref { PrNotice::Push }
        else if repo@ != expected_repo@ { PrNotice::Ignored }
        else if action@ == "completed"@ { PrNotice::WorkflowCompleted }
        else if action@ == "synchronize"@ { PrNotice::Synchronized }
        else if action@ == "closed"@ { PrNotice::Closed }
        else { PrNotice::Ignored }
    ),
{
    if has_branch_ref { PrNotice::Push }
    else if !same_text(repo, expected_repo) { PrNotice::Ignored }
    else if same_text(action, "completed") { PrNotice::WorkflowCompleted }
    else if same_text(action, "synchronize") { PrNotice::Synchronized }
    else if same_text(action, "closed") { PrNotice::Closed }
    else { PrNotice::Ignored }
}

pub fn pr_workflow_completed(event: &str, state: &str, head: &str, expected_head: &str)
    -> (accepted: bool)
    ensures accepted == (event@ == "pull_request"@ && state@ == "completed"@ && head@ == expected_head@),
{
    same_text(event, "pull_request") && same_text(state, "completed") && same_text(head, expected_head)
}

pub fn pr_closed_notice(state: &str, number: Option<u64>, expected_number: u64,
    head: &str, expected_head: &str) -> (accepted: bool)
    ensures accepted == (state@ == "closed"@ && number == Some(expected_number) && head@ == expected_head@),
{
    same_text(state, "closed") && matches_pr_number(number, expected_number)
        && same_text(head, expected_head)
}

pub fn snapshot_outcome(stale: bool, closed: bool, failed: bool, pending: bool)
    -> (outcome: SnapshotOutcome)
    ensures outcome == snapshot_outcome_spec(stale, closed, failed, pending),
{
    if stale {
        SnapshotOutcome::Stale
    } else if closed {
        SnapshotOutcome::Closed
    } else if failed {
        SnapshotOutcome::Failed
    } else if pending {
        SnapshotOutcome::Pending
    } else {
        SnapshotOutcome::Passed
    }
}

pub fn snapshot_outcome_label(outcome: SnapshotOutcome) -> (label: &'static str)
    ensures label@ == match outcome {
        SnapshotOutcome::Stale => "stale"@,
        SnapshotOutcome::Closed => "closed"@,
        SnapshotOutcome::Failed => "failed"@,
        SnapshotOutcome::Pending => "pending"@,
        SnapshotOutcome::Passed => "passed"@,
        SnapshotOutcome::Unknown => "unknown"@,
    },
{
    match outcome {
        SnapshotOutcome::Stale => "stale",
        SnapshotOutcome::Closed => "closed",
        SnapshotOutcome::Failed => "failed",
        SnapshotOutcome::Pending => "pending",
        SnapshotOutcome::Passed => "passed",
        SnapshotOutcome::Unknown => "unknown",
    }
}

pub fn matches_pr_number(observed: Option<u64>, number: u64) -> (matches: bool)
    ensures matches == (observed == Some(number)),
{
    match observed {
        Some(candidate) => candidate == number,
        None => false,
    }
}

pub fn positive_id(observed: Option<u64>) -> (id: Option<u64>)
    ensures id == (match observed { Some(n) if n > 0 => Some(n), _ => None }),
{
    match observed {
        Some(n) if n > 0 => Some(n),
        _ => None,
    }
}

pub fn repository_envelope(object: bool, errors: bool) -> (accepted: bool)
    ensures accepted == (object && !errors),
{
    object && !errors
}

pub fn graphql_errors(null: bool, count: Option<usize>) -> (errors: bool)
    ensures errors == (!null && count != Some(0usize)),
{
    !null && !matches!(count, Some(0))
}

pub fn head_repository_name(bytes: &[u8]) -> (accepted: bool)
    ensures accepted == (exists|i: int| 0 < i && i + 1 < bytes@.len()
        && (#[trigger] bytes@[i]) == 47
        && forall|j: int| 0 <= j < bytes@.len() && i != j ==> (#[trigger] bytes@[j]) != 47),
{
    let mut slash = bytes.len();
    let mut i = 0;
    while i < bytes.len()
        invariant
            i <= bytes.len(),
            slash < i || slash == bytes.len(),
            slash < i ==> bytes@[slash as int] == 47 && 0 < slash && slash + 1 < bytes.len(),
            forall|j: int| 0 <= j < i && j != slash ==> (#[trigger] bytes@[j]) != 47,
        decreases bytes.len() - i,
    {
        if bytes[i] == 47 {
            if slash < i {
                assert(bytes@[slash as int] == 47 && bytes@[i as int] == 47);
                return false;
            }
            if i == 0 || i + 1 == bytes.len() {
                return false;
            }
            slash = i;
        }
        i += 1;
    }
    if slash < bytes.len() {
        assert(bytes@[slash as int] == 47);
        true
    } else {
        false
    }
}

pub fn valid_base_and_mergeability(base: &str, mergeable: &str) -> (accepted: bool)
    ensures accepted == (sha_format(base.spec_bytes()) && (mergeable@ == "MERGEABLE"@
        || mergeable@ == "CONFLICTING"@ || mergeable@ == "UNKNOWN"@)),
{
    valid_sha_text(base) && (same_text(mergeable, "MERGEABLE")
        || same_text(mergeable, "CONFLICTING") || same_text(mergeable, "UNKNOWN"))
}

pub fn complete_check_page(has_next: Option<bool>) -> (complete: bool)
    ensures complete == (has_next == Some(false)),
{
    matches!(has_next, Some(false))
}

pub fn page_count_agrees(collected: usize, advertised: u64, more: bool) -> (valid: bool)
    ensures valid == if more { 0 < collected < advertised } else { collected == advertised },
{
    if more { collected > 0 && (collected as u64) < advertised } else { collected as u64 == advertised }
}

pub enum CheckContext { Run, Status, Unknown }

pub fn check_context(kind: &str) -> (context: CheckContext)
    ensures context == (if kind@ == "CheckRun"@ { CheckContext::Run }
        else if kind@ == "StatusContext"@ { CheckContext::Status }
        else { CheckContext::Unknown }),
{
    if same_text(kind, "CheckRun") { CheckContext::Run }
    else if same_text(kind, "StatusContext") { CheckContext::Status }
    else { CheckContext::Unknown }
}

pub fn new_check_id(known: Option<u64>) -> (fresh: bool)
    ensures fresh == known.is_none(),
{
    known.is_none()
}

pub fn nonempty_latest_ids(ids: &[u64]) -> (nonempty: bool)
    ensures nonempty == (ids@.len() > 0),
{
    ids.len() > 0
}

pub fn nonempty_check_name(name: &str) -> (nonempty: bool)
    ensures nonempty == (name@.len() > 0),
{
    !name.is_empty()
}

pub enum CheckRunState { Completed, Pending, PendingWithConclusion, Unknown }

pub fn check_run_state(status: &str, explicit_null: bool) -> (state: CheckRunState)
    ensures state == (
        if status@ == "COMPLETED"@ { CheckRunState::Completed }
        else if check_class_spec(status@) == CheckClass::Pending
            && status@ != "MISSING"@ && status@ != "EXPECTED"@ {
            if explicit_null { CheckRunState::Pending } else { CheckRunState::PendingWithConclusion }
        } else { CheckRunState::Unknown }
    ),
{
    if completed_check(status) { CheckRunState::Completed }
    else if pending_check_status(status) {
        if explicit_null { CheckRunState::Pending } else { CheckRunState::PendingWithConclusion }
    } else { CheckRunState::Unknown }
}

pub fn completed_check(status: &str) -> (completed: bool)
    ensures completed == (status@ == "COMPLETED"@),
{
    same_text(status, "COMPLETED")
}

pub fn supported_run_conclusion(conclusion: &str) -> (accepted: bool)
    ensures accepted == (check_class_spec(conclusion@) == CheckClass::Passed
        || (check_class_spec(conclusion@) == CheckClass::Failed && conclusion@ != "ERROR"@)),
{
    match classify_check(conclusion) {
        CheckClass::Passed => true,
        CheckClass::Failed => !same_text(conclusion, "ERROR"),
        _ => false,
    }
}

pub fn pending_check_status(status: &str) -> (accepted: bool)
    ensures accepted == (check_class_spec(status@) == CheckClass::Pending
        && status@ != "MISSING"@ && status@ != "EXPECTED"@),
{
    match classify_check(status) {
        CheckClass::Pending => !same_text(status, "MISSING") && !same_text(status, "EXPECTED"),
        _ => false,
    }
}

pub fn supported_commit_status(state: &str) -> (accepted: bool)
    ensures accepted == (state@ == "SUCCESS"@ || state@ == "FAILURE"@ || state@ == "ERROR"@
        || state@ == "PENDING"@ || state@ == "EXPECTED"@),
{
    same_text(state, "SUCCESS") || same_text(state, "FAILURE") || same_text(state, "ERROR")
        || same_text(state, "PENDING") || same_text(state, "EXPECTED")
}

pub fn canonical_set_equal(left: &[u64], right: &[u64]) -> (equal: bool)
    ensures equal == (left@ == right@),
{
    if left.len() != right.len() {
        return false;
    }
    let mut i = 0;
    while i < left.len()
        invariant
            i <= left.len(), left.len() == right.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] left@[j]) == right@[j],
        decreases left.len() - i,
    {
        if left[i] != right[i] {
            return false;
        }
        i += 1;
    }
    assert(left@ =~= right@);
    true
}

pub fn contains_check_id(ids: &[u64], id: u64) -> (present: bool)
    ensures present == (exists|i: int| 0 <= i < ids@.len() && (#[trigger] ids@[i]) == id),
{
    let mut i = 0;
    while i < ids.len()
        invariant
            i <= ids.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] ids@[j]) != id,
        decreases ids.len() - i,
    {
        if ids[i] == id {
            return true;
        }
        i += 1;
    }
    false
}

pub fn latest_members_belong(suite: u64, observed_suites: &[Option<u64>]) -> (complete: bool)
    ensures complete == (forall|i: int| 0 <= i < observed_suites@.len()
        ==> (#[trigger] observed_suites@[i]) == Some(suite)),
{
    let mut i = 0;
    while i < observed_suites.len()
        invariant
            i <= observed_suites.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] observed_suites@[j]) == Some(suite),
        decreases observed_suites.len() - i,
    {
        if !matches_pr_number(observed_suites[i], suite) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn compatible_required_success(
    previous: &str, next: &str, first_workflow: Option<u64>,
    workflow: Option<u64>, new_suite: bool,
) -> (accepted: bool)
    ensures accepted == (previous@ == "SUCCESS"@ && next@ == "SUCCESS"@
        && workflow.is_some() && first_workflow == workflow && new_suite),
{
    same_text(previous, "SUCCESS") && same_text(next, "SUCCESS") && new_suite
        && match workflow { Some(id) => matches_pr_number(first_workflow, id), None => false }
}

pub fn missing_check_state(observed: Option<&str>) -> (state: &str)
    ensures state@ == match observed { Some(state) => state@, None => "MISSING"@ },
{
    match observed { Some(state) => state, None => "MISSING" }
}

/// The legacy consumer accepts GitHub's two non-failing completed check conclusions.
pub fn receipt_state(state: &str, legacy: bool) -> (effective: &str)
    ensures effective@ == (if legacy && (state@ == "NEUTRAL"@ || state@ == "SKIPPED"@)
        { "SUCCESS"@ } else { state@ }),
{
    if legacy && (same_text(state, "NEUTRAL") || same_text(state, "SKIPPED")) { "SUCCESS" } else { state }
}

/// A legacy wait can resume when a notification restores the requested PR revision.
pub fn receipt_wait_outcome(outcome: &str, legacy: bool) -> (effective: &str)
    ensures effective@ == (if legacy && outcome@ == "stale"@ { "pending"@ } else { outcome@ }),
{
    if legacy && same_text(outcome, "stale") { "pending" } else { outcome }
}

pub fn watch_green(outcome: &str, expected: &str, observed: &str, complete: bool, states: &[&str])
    -> (green: bool)
    ensures green == (outcome@ == "passed"@ && expected@ == observed@ && complete
        && states@.len() > 0 && forall|i: int| 0 <= i < states@.len() ==> (#[trigger] states@[i])@ == "SUCCESS"@),
{
    if !same_text(outcome, "passed") || !same_text(expected, observed) || !complete || states.is_empty() {
        return false;
    }
    let mut i = 0;
    while i < states.len()
        invariant i <= states.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] states@[j])@ == "SUCCESS"@,
        decreases states.len() - i,
    {
        if !same_text(states[i], "SUCCESS") { return false; }
        i += 1;
    }
    true
}

pub fn watch_receipt_exit(outcome: &str) -> (code: u8)
    ensures code == (if outcome@ == "green"@ { 0u8 } else if outcome@ == "red"@ { 1u8 }
        else if outcome@ == "stale"@ || outcome@ == "closed"@ { 4u8 }
        else if outcome@ == "timeout"@ { 124u8 } else { 69u8 }),
{
    if same_text(outcome, "green") { 0 } else if same_text(outcome, "red") { 1 }
    else if same_text(outcome, "stale") || same_text(outcome, "closed") { 4 }
    else if same_text(outcome, "timeout") { 124 } else { 69 }
}

pub fn fold_required_checks(states: &[&str]) -> (outcome: SnapshotOutcome)
    ensures outcome == snapshot_outcome_spec(false, false,
        exists|i: int| 0 <= i < states@.len() && check_class_spec((#[trigger] states@[i])@) == CheckClass::Failed,
        exists|i: int| 0 <= i < states@.len() && check_class_spec((#[trigger] states@[i])@) == CheckClass::Pending),
{
    let mut failed = false;
    let mut pending = false;
    let mut i = 0;
    while i < states.len()
        invariant
            i <= states.len(),
            failed == (exists|j: int| 0 <= j < i && check_class_spec((#[trigger] states@[j])@) == CheckClass::Failed),
            pending == (exists|j: int| 0 <= j < i && check_class_spec((#[trigger] states@[j])@) == CheckClass::Pending),
        decreases states.len() - i,
    {
        match classify_check(states[i]) {
            CheckClass::Failed => failed = true,
            CheckClass::Pending => pending = true,
            _ => {},
        }
        i += 1;
    }
    snapshot_outcome(false, false, failed, pending)
}

pub fn snapshot_mergeability(
    state: &str, mergeable: &str, checks: SnapshotOutcome,
) -> (outcome: SnapshotOutcome)
    ensures outcome == (if state@ == "OPEN"@ && mergeable@ == "UNKNOWN"@
        && checks == SnapshotOutcome::Passed { SnapshotOutcome::Unknown } else { checks }),
{
    if pull_request_open(state) && same_text(mergeable, "UNKNOWN")
        && matches!(checks, SnapshotOutcome::Passed) {
        SnapshotOutcome::Unknown
    } else {
        checks
    }
}

pub fn wait_for_pr(outcome: &str) -> (wait: bool)
    ensures wait == (outcome@ == "pending"@),
{
    same_text(outcome, "pending")
}

pub fn finish_pr_wait(outcome: &str, checks_changed: bool, before: &str, after: &str) -> (finish: bool)
    ensures finish == (outcome@ != "pending"@ || checks_changed || before@ != after@),
{
    !wait_for_pr(outcome) || checks_changed || !same_text(before, after)
}

/// Progress subscribers may return on a new observation. Terminal subscribers
/// retain the same reader and deadline for all pending observations.
pub fn finish_watch_mode(until_terminal: bool, outcome: &str, base_changed: bool, progress: bool) -> (done: bool)
    ensures done == (if until_terminal { outcome@ != "pending"@ } else { base_changed || progress }),
{
    if until_terminal { !wait_for_pr(outcome) } else { base_changed || progress }
}

pub fn remember_pr_event(seen: &mut Vec<String>, key: String) -> (fresh: bool)
    ensures
        fresh == !(exists|i: int| 0 <= i < old(seen)@.len() && (#[trigger] old(seen)@[i])@ == key@),
        final(seen)@ == (if fresh { old(seen)@.push(key) } else { old(seen)@ }),
{
    let mut i = 0;
    while i < seen.len()
        invariant
            seen@ == old(seen)@, i <= seen.len(),
            forall|j: int| 0 <= j < i ==> (#[trigger] seen@[j])@ != key@,
        decreases seen.len() - i,
    {
        if seen[i] == key {
            return false;
        }
        i += 1;
    }
    seen.push(key);
    true
}

}
