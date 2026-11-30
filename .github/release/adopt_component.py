"""Open the registered consumer's PR for one verified public component release."""
import argparse
import base64
import hashlib
import json
import re
import subprocess
from urllib.parse import quote, urlencode

from component_update import update, version_key


def api(path, *, data=None, absent=False, pages=False):
    command = ["gh", "api", path]
    if pages:
        command.extend(("--paginate", "--slurp"))
    if data is not None:
        command.extend(("--method", "POST", "--input", "-"))
    result = subprocess.run(
        command, input=None if data is None else json.dumps(data),
        capture_output=True, text=True, timeout=60,
    )
    if result.returncode:
        if absent and "(HTTP 404)" in result.stderr:
            return None
        raise RuntimeError(f"GitHub rejected {path}: {result.stderr.strip()}")
    return json.loads(result.stdout)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def slug(value):
    return isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", value)


def oid(value):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{40}", value)


def content(repository, path, ref):
    entry = api(f"repos/{repository}/contents/{quote(path)}?ref={ref}")
    require(entry["encoding"] == "base64" and entry["type"] == "file", f"invalid GitHub file: {path}")
    return base64.b64decode(entry["content"]).decode()


def existing_pull(repository, base, branch):
    query = urlencode({"state": "all", "base": base, "head": f"{repository.split('/')[0]}:{branch}"})
    pulls = api(f"repos/{repository}/pulls?{query}")
    require(len(pulls) <= 1, "multiple PRs for the same component release")
    if not pulls:
        return None
    [pull] = pulls
    require(pull["head"]["repo"]["full_name"] == repository, "ambiguous component PR repository")
    return pull


def verified_head(repository, branch, path, render):
    reference = api(f"repos/{repository}/git/ref/heads/{quote(branch)}", absent=True)
    if reference is None:
        return None
    head = reference["object"]["sha"]
    commit = api(f"repos/{repository}/git/commits/{head}")
    require(len(commit["parents"]) == 1, "unexpected component branch history")
    parent = commit["parents"][0]["sha"]
    outcome, candidate = render(content(repository, path, parent))
    require(outcome == "changed" and content(repository, path, head) == candidate,
            "component branch contains an unexpected pin")
    comparison = api(f"repos/{repository}/compare/{parent}...{head}")
    require([entry["filename"] for entry in comparison["files"]] == [path],
            "component branch changes files outside the registered pin")
    return head


def create_branch(repository, branch, base_sha, path, candidate, message, render):
    base_commit = api(f"repos/{repository}/git/commits/{base_sha}")
    tree = api(f"repos/{repository}/git/trees", data={
        "base_tree": base_commit["tree"]["sha"],
        "tree": [{"path": path, "mode": "100644", "type": "blob", "content": candidate}],
    })
    commit = api(f"repos/{repository}/git/commits", data={
        "message": message, "tree": tree["sha"], "parents": [base_sha],
    })
    try:
        api(f"repos/{repository}/git/refs", data={"ref": f"refs/heads/{branch}", "sha": commit["sha"]})
    except (RuntimeError, subprocess.TimeoutExpired):
        # A retry or competing event might already have published the branch.
        if verified_head(repository, branch, path, render) is None:
            raise


def branch_name(binary, tag):
    label = tag.lower().replace(".", "-")
    identity = hashlib.sha256(tag.encode()).hexdigest()[:12]
    return f"feature/component-update-{binary}-{label}-{identity}"


def newer_pending(repository, base, binary, tag):
    query = urlencode({"state": "open", "base": base, "per_page": 100})
    pages = api(f"repos/{repository}/pulls?{query}", pages=True)
    prefix = f"chore(deps): 更新 {binary} 至 "
    for pull in (pull for page in pages for pull in page):
        head = pull["head"]
        if not head["repo"] or head["repo"]["full_name"] != repository or not pull["title"].startswith(prefix):
            continue
        other = pull["title"].removeprefix(prefix)
        if other.startswith("v") and head["ref"] == branch_name(binary, other):
            try:
                if version_key(other[1:]) > version_key(tag[1:]):
                    return True
            except ValueError:
                continue
    return False


def adopt(source_repo, source_sha, tag, channel, *, replay=False):
    require(slug(source_repo) and oid(source_sha), "invalid source repository or commit")
    require(re.fullmatch(r"v[0-9A-Za-z][0-9A-Za-z.-]*", tag), "invalid release tag")
    require(channel in ("preview", "stable"), "invalid release channel")
    config = json.loads(content(source_repo, ".chrono-harness/release.json", source_sha))
    consumer = config["consumer"]
    if not replay and channel not in consumer.get("update", []):
        return {"state": "disabled"}
    require(config["kind"] == "binary", "component updates require a binary release")
    binary, repository, base, path = config["binary"], consumer["repository"], consumer["branch"], consumer["pin"]
    require(re.fullmatch(r"chrono-[a-z0-9-]+", binary) and slug(repository)
            and re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._/-]*", base),
            "invalid registered repository, branch or component")
    require(path == ".config/mise/conf.d/chrono-harness.toml", "invalid registered binary pin path")

    reference = api(f"repos/{source_repo}/git/ref/tags/{quote(tag)}")
    require(reference["object"]["type"] == "commit" and reference["object"]["sha"] == source_sha,
            "published tag does not reference the selected source commit")
    release = api(f"repos/{source_repo}/releases/tags/{quote(tag)}")
    branch = branch_name(binary, tag)

    def render(original):
        return update(original, source_repo, binary, tag, channel, release)

    pull = existing_pull(repository, base, branch)
    if pull is not None:
        return {"state": "existing", "url": pull["html_url"], "pr_state": pull["state"]}

    base_sha = api(f"repos/{repository}/git/ref/heads/{quote(base)}")["object"]["sha"]
    state, candidate = render(content(repository, path, base_sha))
    if state != "changed":
        return {"state": state}
    if newer_pending(repository, base, binary, tag):
        return {"state": "superseded"}
    title = f"chore(deps): 更新 {binary} 至 {tag}"
    if verified_head(repository, branch, path, render) is None:
        create_branch(repository, branch, base_sha, path, candidate, title, render)

    body = (
        f"更新 {binary} 的固定发行版本及 Linux x86_64、macOS arm64 SHA-256。"
        f"该提交供本仓通常的 PR 检查和落地验收使用。"
        f" [发行原件](https://github.com/{source_repo}/releases/tag/{tag})"
    )
    try:
        pull = api(f"repos/{repository}/pulls", data={"title": title, "head": branch, "base": base, "body": body})
    except (RuntimeError, subprocess.TimeoutExpired):
        pull = existing_pull(repository, base, branch)
        if pull is None:
            raise
        return {"state": "existing", "url": pull["html_url"], "pr_state": pull["state"]}
    return {"state": "opened", "url": pull["html_url"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-repo", required=True)
    parser.add_argument("--source-sha", required=True)
    parser.add_argument("--tag", required=True)
    parser.add_argument("--channel", required=True, choices=("preview", "stable"))
    parser.add_argument("--replay", action="store_true",
                        help="explicitly adopt a published release for its registered consumer")
    arguments = parser.parse_args()
    print(json.dumps(adopt(arguments.source_repo, arguments.source_sha, arguments.tag, arguments.channel,
                           replay=arguments.replay)))


if __name__ == "__main__":
    main()
