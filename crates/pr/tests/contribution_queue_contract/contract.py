"""Offline CLI contract. Run with the absolute path of an installed chrono-pr.

historical.json preserves the #229 request tapes (also shared by #226) and
the independently compared normalized JSON receipt digests. The extra cases
exercise the transport and CLI methods absent from those historical tapes.
"""
import copy
import hashlib
import json
import os
from pathlib import Path
import re
import sys
from urllib.parse import parse_qs, urlsplit

HERE = Path(__file__).resolve().parent
REPO = "the-omega-institute/trureturing"
ROOT = "/repos/" + REPO
MEMBERS = "/orgs/the-omega-institute/members"
CHECKS = ROOT + "/commits/" + "a" * 40 + "/check-runs"
STATUS = ROOT + "/commits/" + "a" * 40 + "/status"
GET = ["api", "--hostname", "github.com", "--method", "GET",
       "-H", "Accept: application/vnd.github+json",
       "-H", "X-GitHub-Api-Version: 2022-11-28",
       "-H", "Cache-Control: no-cache"]
PRIVATE = "private diagnostics and response body"


def require(condition, detail):
    if not condition:
        raise AssertionError(detail)


def check_request(args, request):
    require(args[:-1] == GET, args)
    url = urlsplit(args[-1])
    require(not (url.scheme or url.netloc or url.fragment), args)
    require(url.path == request["path"], (url.path, request["path"]))
    params = parse_qs(url.query, keep_blank_values=True, strict_parsing=True)
    nonce = params.pop("_cq_observation", [])
    require(len(nonce) == 1 and re.fullmatch(r"[0-9a-f]{32}", nonce[0]), args)
    require(params == {k: [v] for k, v in request["params"].items()}, args)
    return nonce[0]


def mock_gh():
    # The only executable on the child's PATH. Log before validating, so a
    # rejected unexpected call cannot masquerade as an expected API error.
    directory = Path.cwd()
    calls = directory / "calls.jsonl"
    index = len(calls.read_text().splitlines()) if calls.exists() else 0
    args = sys.argv[2:]
    stdin = sys.stdin.read()
    with calls.open("a") as log:
        log.write(json.dumps({"args": args, "stdin": stdin}) + "\n")
    tape = json.loads((directory / "tape.json").read_text())
    require(index < len(tape), ("unexpected request", args))
    request = tape[index]
    check_request(args, request)
    require(stdin == "", stdin)
    exit_code = 0
    if request.get("fault"):
        print(PRIVATE)
        print(PRIVATE, file=sys.stderr)
        exit_code = 1
    elif request.get("invalid_json"):
        print(PRIVATE)
    else:
        print(json.dumps(request["body"]))
    sys.stdout.flush()
    sys.stderr.flush()
    with (directory / "delivered.jsonl").open("a") as log:
        log.write(json.dumps({"index": index, "exit": exit_code}) + "\n")
    return exit_code


def normalized(value):
    from datetime import datetime
    if isinstance(value, dict):
        result = {}
        for key, item in value.items():
            if key in ("started_at", "completed_at", "observed_at", "validated_at"):
                require(isinstance(item, str) and re.fullmatch(
                    r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,9})?Z", item
                ), (key, item))
                datetime.strptime(item[:19], "%Y-%m-%dT%H:%M:%S")
                result[key] = "<observation-time>"
            else:
                result[key] = normalized(item)
        return result
    if isinstance(value, list):
        return [normalized(item) for item in value]
    return value


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()


def run(binary, tape, args, exit_code, *, help_output=False, missing_gh=False):
    import shlex
    import subprocess
    import tempfile
    with tempfile.TemporaryDirectory(prefix="chrono-pr-contract-") as scratch:
        directory = Path(scratch)
        (directory / "tape.json").write_text(json.dumps(tape))
        gh = directory / "gh"
        if not missing_gh:
            # Absolute interpreter and script paths also work with spaces.
            gh.write_text("#!/bin/sh\nexec " + shlex.join(
                [sys.executable, "-I", "-B", str(Path(__file__).resolve()), "--mock-gh"]
            ) + ' "$@"\n')
            gh.chmod(0o700)
        result = subprocess.run(
            [str(binary), "contribution-queue", *args], cwd=directory,
            env={"PATH": str(directory), "HOME": str(directory),
                 "TMPDIR": str(directory), "LC_ALL": "C"},
            stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=120,
        )
        log = directory / "calls.jsonl"
        calls = [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []
        require(len(calls) == len(tape), (len(calls), len(tape), result.stdout, result.stderr))
        delivered_log = directory / "delivered.jsonl"
        delivered = [json.loads(line) for line in delivered_log.read_text().splitlines()] if delivered_log.exists() else []
        require(delivered == [{"index": i, "exit": int(bool(request.get("fault")))}
                              for i, request in enumerate(tape)], delivered)
        nonces = set()
        for call, request in zip(calls, tape):
            require(call["stdin"] == "", call)
            nonce = check_request(call["args"], request)
            require(nonce not in nonces, ("reused observation nonce", nonce))
            nonces.add(nonce)
        require(result.returncode == exit_code, (result.returncode, exit_code, result.stdout, result.stderr))
        require(result.stderr == "", result.stderr)
        require(PRIVATE not in result.stdout, result.stdout)
        if help_output:
            require("--repo" in result.stdout and "--pr" in result.stdout, result.stdout)
            return None
        return normalized(json.loads(result.stdout))


def args_for(number=None):
    return ["--repo", REPO] + ([] if number is None else ["--pr", str(number)])


def empty_receipt(number, repo=REPO):
    time = "<observation-time>"
    return {"schema_version": "contribution-queue.v1", "status": "ok", "repo": repo,
            "snapshot": {"started_at": time, "completed_at": time, "focused_pr": number,
                         "atomic": False, "owner_visibility": "unverified",
                         "issues_scanned": number is None},
            "prs": {"ready": [], "waiting": []}, "issues": {"triage": []},
            "excluded_owners": {"prs": 0, "issues": 0}}


def error_receipt(code, message, number=None, repo=REPO):
    result = empty_receipt(number, repo)
    result.update(status="error", error={"code": code, "message": message})
    return result


def api_error(path):
    return (f"GitHub GET failed: {path}; check repository, Members/read:org, "
            "Actions, Checks and Administration read rights")


def page(request, body, number=1):
    result = copy.deepcopy(request)
    result["params"]["page"] = str(number)
    result["body"] = body
    return result


def replace_pages(tape, path, bodies):
    expanded = []
    for request in tape:
        if request["path"] == path:
            expanded.extend(page(request, body, i) for i, body in enumerate(bodies, 1))
        else:
            expanded.append(request)
    return expanded


def main():
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("chrono_pr", type=Path, help="path to the independently installed executable")
    binary = parser.parse_args().chrono_pr.resolve(strict=True)
    fixture = json.loads((HERE / "historical.json").read_text())
    cases = fixture["cases"]
    require(len(cases) == 50, "all 50 historical snapshots are required")
    tapes = [[fixture["requests"][i] for i in case["requests"]] for case in cases]
    passed = 0

    def replay(name, tape, args, exit_code, *, expected=None, expected_digest=None, **options):
        nonlocal passed
        try:
            actual = run(binary, tape, args, exit_code, **options)
            if expected_digest is not None:
                require(digest(actual) == expected_digest, (expected_digest, actual))
            else:
                require(actual == expected, (expected, actual))
        except Exception as exc:
            raise AssertionError(name) from exc
        passed += 1
        print(f"PASS {name}", flush=True)
        return actual

    for index, (case, tape) in enumerate(zip(cases, tapes)):
        name = f"{case['name']} [{index}]"
        if index == 16:
            name += " / test_cli_error_is_versioned_json_and_nonzero"
        receipt = replay(name, tape, args_for(case["focused"]), case["exit"],
                         expected_digest=case["digest"])
        if index == 7:
            baseline = receipt

    full = tapes[26]  # successful, full queue with one excluded owner PR and issue
    focused = tapes[7]
    # Actual owner selection: exact paths plus complete empty classification.
    owner = copy.deepcopy(focused[4])
    owner["path"] = ROOT + "/pulls/8"
    owner["body"] = copy.deepcopy(full[4]["body"][1])
    expected = empty_receipt(8)
    expected["excluded_owners"]["prs"] = 1
    expected["snapshot"].update(repository_id=1, owner_visibility="active_membership_and_admin_enumeration_rechecked")
    replay("test_focused_owner_cli_excludes_before_ci_and_list_queries",
           focused[:4] + [owner] + focused[-3:], args_for(8), 0, expected=expected)

    # The generic Python transport's arbitrary head query is not a public
    # native CLI input. Exercise the same escaping obligation on an actual
    # policy path with a Git ref containing shell metacharacters.
    branch = "queue/topic$literal&hash#"
    escaped = "queue%2Ftopic%24literal%26hash%23"
    encoded = copy.deepcopy(focused)
    for request in encoded:
        if request["path"].endswith("/pulls/7"):
            request["body"]["base"]["ref"] = branch
        if "/branches/dev" in request["path"]:
            request["path"] = request["path"].replace("/branches/dev", "/branches/" + escaped)
    # The policy response is unchanged. Only the selected base ref differs.
    baseline["prs"]["ready"][0]["base_ref"] = branch
    replay("test_explicit_get_no_shell_cache_busting_and_untrusted_strings",
           encoded, args_for(7), 0, expected=baseline)

    # Uncounted roster: ensure the second page's owner actually affects the
    # exclusions. A full last page also requires the empty sentinel page.
    roster = [{"login": "maintainer"}] + [{"login": f"extra-{i}"} for i in range(99)]
    for name, bodies in [
        ("short last page", [roster, [{"login": "owner"}]]),
        ("full last page", [roster[:-1] + [{"login": "owner"}], []]),
    ]:
        replay("test_complete_pagination_including_full_last_page: " + name,
               replace_pages(full, MEMBERS, bodies), args_for(), 0,
               expected_digest=cases[26]["digest"])

    # Counted check-run pages: the required check on page two must be read.
    checks = full[8]["body"]["check_runs"]
    optional = [{"id": 1000 + i, "name": f"optional-{i}", "head_sha": "a" * 40,
                 "status": "completed", "conclusion": "success", "app": {"id": 15368}}
                for i in range(99)]
    counted = [{"total_count": 101, "check_runs": [checks[0]] + optional},
               {"total_count": 101, "check_runs": [checks[1]]}]
    replay("test_counted_lists_paginate_and_later_page_errors_abort: complete",
           replace_pages(full, CHECKS, counted), args_for(), 0, expected_digest=cases[26]["digest"])
    replay("counted full last page requires no extra query",
           replace_pages(full, CHECKS, [{"total_count": 100, "check_runs": checks + optional[:-1]}]),
           args_for(), 0, expected_digest=cases[26]["digest"])
    # Combined status pagination, including a required conflict only on page two.
    conflict = tapes[32]
    failure = next(r["body"]["statuses"][0] for r in conflict if r["path"] == STATUS)
    statuses = [{"id": i + 1000, "context": f"optional-{i}", "state": "success"} for i in range(100)]
    replay("combined status pagination preserves required conflict",
           replace_pages(conflict, STATUS, [{"total_count": 101, "statuses": statuses},
                                            {"total_count": 101, "statuses": [failure]}]),
           args_for(), 0, expected_digest=cases[32]["digest"])

    first_check = full[8]
    for label, bodies, code, message in [
        ("truncation", [{"total_count": 101, "check_runs": checks}],
         "pagination_incomplete", f"Incomplete list from {CHECKS}; retry scan"),
        ("changed count", [counted[0], {"total_count": 102, "check_runs": [checks[1]]}],
         "pagination_changed", f"List count missing or changed: {CHECKS}; retry scan"),
        ("overrun", [{"total_count": 1, "check_runs": checks}],
         "pagination_changed", f"List grew while paginating {CHECKS}; retry scan"),
    ]:
        replay("test_counted_pagination_detects_truncation_and_duplicate_pages: " + label,
               full[:8] + [page(first_check, body, i) for i, body in enumerate(bodies, 1)],
               args_for(), 2, expected=error_receipt(code, message))
    replay("test_counted_pagination_detects_truncation_and_duplicate_pages: duplicate",
           full[:2] + [page(full[2], roster), page(full[2], roster, 2)], args_for(), 2,
           expected=error_receipt("pagination_changed", f"Duplicate item while paginating {MEMBERS}; retry scan"))
    second_fault = {**page(first_check, counted[1], 2), "fault": True}
    replay("test_counted_lists_paginate_and_later_page_errors_abort: later failure",
           full[:8] + [page(first_check, counted[0]), second_fault], args_for(), 2,
           expected=error_receipt("api_error", api_error(CHECKS)))

    for fault, code, message in [
        ("fault", "api_error", api_error("/user")),
        ("invalid_json", "invalid_api_response", "GitHub GET returned invalid JSON: /user"),
    ]:
        replay("test_api_error_and_invalid_json_do_not_leak_raw_body: " + fault,
               [{**full[0], fault: True}], args_for(), 2, expected=error_receipt(code, message))
    replay("missing gh is unavailable", [], args_for(), 2, missing_gh=True,
           expected=error_receipt("api_unavailable", "GitHub GET unavailable: /user; check gh authentication/network"))
    replay("test_documented_help_from_unrelated_working_directory", [], ["--help"], 0, help_output=True)
    replay("short help", [], ["-h"], 0, help_output=True)
    replay("inline arguments", focused, [f"--repo={REPO}", "--pr=7"], 0,
           expected_digest=cases[7]["digest"])
    for opts, number, repo, code, message in [
        (args_for(0), 0, REPO, "invalid_pr", "PR number must be a positive integer"),
        (args_for(-1), -1, REPO, "invalid_pr", "PR number must be a positive integer"),
        (args_for("abc"), None, REPO, "invalid_arguments", "PR number must be an integer"),
        (args_for() + ["--pr"], None, REPO, "invalid_arguments", "A repository or PR argument is missing"),
        (args_for() + ["--unknown", "value"], None, REPO, "invalid_arguments", "Unknown contribution queue option"),
        (["--repo", "not/a/repo"], None, "not/a/repo", "invalid_repository", "Use an organization/repository name on github.com"),
        ([], None, "", "invalid_repository", "Use an organization/repository name on github.com"),
    ]:
        replay(f"invalid arguments {opts}", [], opts, 2, expected=error_receipt(code, message, number, repo))

    print(f"{passed} chrono-pr contribution queue CLI scenarios passed")


if __name__ == "__main__":
    sys.exit(mock_gh() if sys.argv[1:2] == ["--mock-gh"] else main())
