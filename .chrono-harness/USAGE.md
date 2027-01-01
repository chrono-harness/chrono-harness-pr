# Developing chrono-harness-pr

[简体中文](USAGE.zh-CN.md) · [Product guide](../README.md) · [Agent guide](../CLAUDE.md) · [SPEC](../spec/catalog.json) · [Project overview](https://github.com/chrono-harness/chrono-harness-main)

Use `chrono-pr` to open PRs, check exact commits and wait for GitHub checks. Each remote query reads GitHub. Submit PRs to `dev`. Stable releases come from `main`.

## Set up a checkout

Run these commands at the root. At the start of a task rerun setup, then reread [AGENTS.md](../AGENTS.md). It points to the complete guide with the [selected rules](rules.json) and local instructions.

```sh
mise trust
mise run harness-setup
```

On branches, tags and detached HEADs, ordinary setup resolves the latest public stable release of each selected Chrono command on every run. The [installation request](installer/request.json) follows the [template answers](template-answers.yml). Use `tool_versions` for per-tool exceptions when rendering the request. For a temporary override run `CHRONO_TOOL_CHANNEL=preview mise run harness-setup`. Substitute `stable` or an exact `v` tag as needed. Rerun ordinary setup to restore the host selection.

mise reads versions and platform checksums from `.chrono-harness/state/tool-selection/versions.toml` and uses the [pinned recipe](../.config/mise/conf.d/chrono-harness.toml) for commands without a selection. Check GitHub with `mise exec -- chrono-pr pr-status --pr NUMBER --head-sha SHA`, replacing both values. PR operations show other local reminders on stderr. Use `mise exec -- chrono-pr pr-reminders` for offline lookup only.

The local check calls [the registered installer](ci/install.sh) to link its tools before running `.chrono-harness/bin/chrono-harness check`. CI supplies [fixed Actions](ci/fixed-components/action.yml) updated through dependency PRs and uses the pinned recipe for the remaining check tools. Native tests build the candidate from source.

<a id="本仓验证"></a>

## Check a change

Run `mise exec -- ./check.sh` at the root. [crates/pr](../crates/pr) contains the product. Local and GitHub checks use the same Git changes, proof roots and native test registrations. macOS verifies the production PR status logic and independent expectations, native PR behavior and release configuration. Linux verifies process group exit. The summary job reads the originals.

## Preserve diagnostics

Native checks launch builds or tests through `chrono-host-bootstrap native-scratch run PROGRAM [ARG ...]`. Each child receives its private directory in `CHRONO_NATIVE_SCRATCH`. Successful runs can be reclaimed after readers exit. Failed or interrupted runs stay for 86,400 seconds and live leases extend protection. Copy needed diagnostics and verify their digests within that window.

Unit reports, collectors and troubleshooting use originals registered with the runner. [Retention policy](retention.json) starts at 24 hours. On first adoption, setup initializes missing policy. Commit it and maintain it in the host so other producers can still use it after template changes. Original producers remain responsible for unregistered files created earlier. Copy reports and originals to durable storage within the window.

For successful full local checks, the runner releases the fixed path and references for `.chrono-harness/state/collection/check.json` only after expiry and reader and handoff checks.

Run `mise run harness-maintain-checks` for one maintenance pass. Where event maintenance is configured, business events wake the service and the exclusive coordinator lease holder runs the command. The template supplies only the command. The next successful pass over that directory reclaims expired, unreferenced outputs. Without events or explicit maintenance they stay on disk.

## What the proofs cover

For linked scratch, Verus verifies the decision that accepts only the registered directory, program, empty arguments and tested script digest. The native deployment test supplies the JSON fields and script hash through serde_json and sha2. Separate sh tests exercise the actual adapter with command doubles. The service and producer enforce leases and expiry at runtime.

- The CLI passes the byte count or system error from `File::write` to `write_step`. It assumes a successful count fits the remaining slice and relies on Rust's `io::ErrorKind` for interruption. Progress strictly increases the offset. Only a complete write flushes. Flush failure preserves the total. Descriptor duplication, write or flush failure exits 2. The error event includes business status and bytes published. Production and independent expectation roots compile the CLI decision source. Actual descriptors determine system call success and stderr availability.
- `serde_json::Value::pointer` reads GraphQL paths. `Value::as_str` returns original strings. Missing, null and non-string fields reach `snapshot_branch_oids` as absent. The proof covers active field selection, SHA validation and error order. Both `pr-status` and `pr-watch` consume those commits. Independent proofs and a gh double exercise this path.
- Snapshot proofs consume decoded fields, booleans, IDs and arrays. `serde_json` and `json_syntax` handle syntax and duplicate members. Rust ordered sets sort unique IDs and maps look up suites by original ID. Verus checks each latest set and suite membership. Output retains configured check order. Shared logic determines precedence between missing and failed checks. Verus bounds the next wait by the remaining budget. The host clock and gh responses are external inputs.
- `pr-status`, `pr-open` and `pr-watch` share check-context logic. Lookups return values registered in this observation. JSON distinguishes explicit null conclusions from missing or mistyped ones. The decision preserves rejection order for duplicate IDs, pending conclusions, suite commits and latest sets.
- After the proved reply classification, `pr-open` reads the creation receipt. Rust `str::from_utf8` validates bytes and `str::trim` strips Unicode White_Space. The adapter passes that observation and raw configured repository bytes to `creation_number`. Production and independent proofs bind the HTTPS host, repository, `/pull/` path and ASCII decimal number. Only a valid number registers a reminder before GitHub readback. The command receipt retains original child status and output bytes.

## Change the template language

Use the links above to read either edition. To switch the generated project language between English and Simplified Chinese, run this in a clean checkout and commit generated files with the answers.

```sh
uvx --from copier==9.19.1 copier update --vcs-ref :current: --answers-file .chrono-harness/template-answers.yml --skip-answered --ask language
```

<a id="工作树自动维护"></a>

## Automatic worktree maintenance

In the primary checkout, `mise run harness-setup` installs the [pinned worker](maintenance-worker.toml). Every two hours it reads [this host's cleanup policy](cleanup.json). After six hours of inactivity in a linked worktree, the worker checks for users and preserves source changes before cleanup. The original branch stays unchanged. Protected directories remain in place.

For recovery, read the original commit, index and working tree references in the receipt. See the [worktree recovery guide](https://github.com/chrono-harness/chrono-harness-worktree/blob/v0.1.36/README.md#到期工作树在哪一轮进入清理).

On macOS arm64 and Linux x86_64 install Worktree 0.5.0 or newer before enabling `linked_scratch_maintenance` in [worktree.json](worktree.json). After handoff, the worker holds exclusive leases and runs the [primary checkout's adapter](maintain-linked.sh). It verifies Host Bootstrap against that checkout's selected checksum and passes the lock descriptors to the producer in the linked checkout. Host Bootstrap checks ownership, leases and 86,400 seconds since the last write before reclaiming directories in `target/native-checks`. Save needed diagnostics within that window. Read the linked maintenance results in the worker receipt. This operation leaves report originals to their own retention policy and is independent of `mise run harness-maintain-checks`. Remove the registration before reverting to an older worker.

CI and linked checkouts skip installation. Run `CHRONO_WORKTREE_TIMER=off mise run harness-setup` to skip installation for this invocation only. To disable an installed service, run the following command from the primary checkout.

```sh
mise exec -- chrono-worktree host-maintenance-uninstall --host-root . --label-prefix chrono.worktree
```
