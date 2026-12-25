# chrono-harness-pr

[English](README.md) · [开发指南](.chrono-harness/USAGE.zh-CN.md) · [产品规范](spec/catalog.zh-CN.json)

`chrono-pr` 通过 GitHub CLI 打开 PR、查询指定提交、等待检查。操作 PR 时会顺带显示本地待办，无需在任务开始、结束或交接时单独查询提醒。

## 安装与更新

在本仓开发时按[开发指南](.chrono-harness/USAGE.zh-CN.md)安装。每次运行 `mise run harness-setup` 默认选择 `chrono-pr` 最新公开正式版。在下文示例的 `chrono-pr` 前加 `mise exec --` 即可使用本次选择，例如 `mise exec -- chrono-pr --help`。

独立安装时选定一个固定的 [Release](https://github.com/chrono-harness/chrono-harness-pr/releases)，下载平台对应的 `chrono-pr-macos-aarch64` 或 `chrono-pr-linux-x86_64` 和该版本的 `SHA256SUMS`。核对文件 SHA-256，在工作树以外安装为可执行的 `chrono-pr`。升级和回退均选择所需标签，按同样方式校验、替换该命令。使用已有的 `gh` 登录身份。

运行 `CHRONO_CLI_LOCALE=zh-CN chrono-pr --help` 查看中文帮助。此设置也适用于贡献队列帮助、本地提醒和等待提示。未设置或值无法识别时使用英文。JSON 和外部错误保留原文。

## 配置与使用

在工作树的 `.chrono-harness/pr.json` 填写仓库、目标分支、分支要求的检查名及调用上限。也可通过 `--host-root` 指定工作树，或通过 `--config` 指定其下的配置文件。

已登记 `.chrono-harness/pr-policy.json` 的宿主可以忽略本地 `.chrono-harness/pr.json`。首次 `pr-open` 在缺少默认配置时读取策略，从 Git 的 `origin` 绑定 GitHub 仓库，从匹配的 Actions 事件或远端 HEAD 绑定默认目标分支。生成的配置保留通用及同仓检查和工作树来源设置，并继续执行正常的建单与回读。显式 `--config` 或已有的默认配置仍由原读取路径验证。

```json
{
  "schema": "chrono-pr-config/v3",
  "repository": "chrono-harness/chrono-harness-runner",
  "base": "main",
  "gh": "gh",
  "required_checks": ["check"],
  "api_timeout_seconds": 60,
  "watch_timeout_seconds": 3600,
  "output_limit_bytes": 1048576
}
```

将下列示例中的 PR 编号、分支和变量替换为实际值。先用 `pr-status` 核对完整提交。从 v0.3.0 起请移除事件管道和输入重定向。等待命令忽略标准输入。Chrono PR 永久禁用所有 Webhook，包括第三方转发和 GitHub App 订阅。开发机只需能通过 `gh` 主动访问 GitHub，无需公网地址和入站端口。

```sh
chrono-pr pr-merge-watch --pr 42 --head-sha "$head_sha"
chrono-pr pr-open --head my-branch --head-sha "$head_sha" --title "$title" --body-file body.md
chrono-pr pr-open --head my-branch --resolve-head --message-file message.md
chrono-pr pr-status --pr 42 --head-sha "$head_sha"
chrono-pr pr-status --pr 42 --head-sha "$head_sha" --base integration/topic
chrono-pr pr-watch --pr 42 --head-sha "$head_sha" --run "$run_id"
chrono-pr contribution-queue --repo ORGANIZATION/REPOSITORY
chrono-pr contribution-queue --repo ORGANIZATION/REPOSITORY --pr 42
chrono-pr pr-watch --pr 42 --head-sha "$head_sha"
chrono-pr pr-watch --pr 42 --head-sha "$head_sha" --until-terminal
chrono-pr pr-watch --pr 42 --head-sha "$head_sha" --protected-receipt --base dev
```

### 创建 PR 与核对来源

配置可选的 `gh_app` 为凭据程序路径。建单前调用 `token --auto` 获取应用凭据。其他 GitHub 调用在已有 `GITHUB_TOKEN` 时刷新该凭据。启用此配置后优先使用新凭据，缺少可用结果时沿用 GitHub CLI 的仓库令牌或本机认证。凭据程序和 GitHub 调用共享命令时限。

`pr-open --watch-receipt` 在建单或复用成功后立即输出编号。草稿到此返回，普通 PR 直接等待 GitHub 检查，并使用保护分支上的实时 required checks 输出 `PR_WATCH_RESULT`。建单和等待共用本次操作选定的仓库、base 和 head。

`pr-open --message-file FILE` 读取首行作为标题，允许标题后用一个空行分隔正文。正文中后续空行和行尾按原字节提交。与 `--resolve-head` 搭配时，用远端分支首次回读的提交绑定本次操作。

需要在 CI 采用本地工作树来源的宿主，在 `.chrono-harness/pr.json` 增加以下可选字段。选择支持 `worktree-origin` 子命令的 `chrono-ci`，并登记本地检查生成的上下文路径。

```json
{
  "worktree_origin": {
    "program": "chrono-ci",
    "context": ".chrono-harness/state/local/context.json"
  }
}
```

仅当 `pr-open` 需要创建 PR 时，它才从工作树根运行 `PROGRAM worktree-origin --context PATH`。相对路径以工作树为准，裸程序名通过 `PATH` 查找。程序使用 `api_timeout_seconds` 和 `output_limit_bytes`，仅继承 `PATH`。`pr-open` 核对来源行中的分支与 `--head` 的分支部分一致，然后将来源行和一个空行放到正文前面。两种消息输入都保留正文与末尾的 agent 记录。程序无法运行、返回失败或输出无效时，创建在调用 GitHub 前终止，结果为 `unknown`，已启动程序的原始回执随 JSON 返回。已有匹配 PR 直接复用。省略此字段的宿主按原样提交正文。

`pr-status --base BRANCH` 将本次查询绑定到指定目标分支，继续使用配置中的必需检查列表。用于其他分支时，先确认这组检查适用于该分支。分支不符返回 unknown（2），head 变化返回 stale（4）。不传此参数时使用配置的 base。

`pr-open` 支持 `--draft`，复用已有匹配的 PR。显式传入 `--auto-merge` 时，CLI 在核对打开的 PR 及 head 后，对非草稿按登记的必需检查处理。检查失败时保留失败及退出码 1。检查待定且目标分支保护覆盖登记项时，只向 GitHub 请求对固定 head 排队。保护项不全时保留 pending，读取保护失败时返回 unknown。检查通过后才允许立即合并。成功请求写入 `auto_merge_requested: true`；实际合并从 GitHub 回读。通过 `--head OWNER:BRANCH` 指定同名仓库的 fork，按该来源仓解析分支与提交，并在目标仓查找、创建与回读 PR。创建得到有效编号后即保存提醒，回读失败也可按编号重新查询。远端命令的标准输出为 `chrono-pr-result/v3` JSON，含提交、检查、合并身份及实际子进程的 argv、退出状态和有界输出字节。收到信号时，进程回执的 `exit_signal` 记录实际信号，`exit_code` 为 `null`。命令退出码分别为 0（成功）、1（检查失败或关闭）、2（错误或未知）、3（待定）、4（提交已变化）。如出现 `reminder_error`，远端结果仍可使用，本次本地提醒更新失败。

### 本地提醒

`pr-open`、`pr-status`、`pr-watch` 和 `pr-merge-watch` 在结束时把当前工作树同仓库的其他待办写到标准错误，例如 `Local PR reminders: #41 #43 #44 ...`。最多显示三个编号，省略号表示还有更多。无待办时静默。提醒不发起远端请求，不改变标准输出协议或退出码。编号来自本地记录，实时状态以 GitHub 查询为准。

提醒存放于工作树的 `.chrono-harness/pr-reminders.sqlite3`，应加入宿主的 Git 忽略规则。只有本工具创建的 PR 会登记。查到关闭或合并即移除。操作 PR 时清除创建已满 30 天的记录。手动诊断命令 `pr-reminders` 离线清理过期记录并列出完整待办。SQLite 在提交删除时交还空闲页，已有提醒库在首次使用时转换一次格式。工作树被回收时整个本地库随之删除。检查原件的窗口和维护入口见[开发机检查原件](.chrono-harness/USAGE.zh-CN.md)。

### 冲突与等待

当 GitHub 确认指定提交的 PR 有合并冲突时，`pr-open`、`pr-status` 和 `pr-watch` 默认立即返回 `conflict`，退出码为 1。建单回读遇到冲突会保留 PR 编号，并在请求自动合并前返回。要继续处理这个 PR，可在本次命令显式传入 `--allow-conflict`。例如 `chrono-pr pr-status --pr 42 --head-sha "$head_sha" --allow-conflict` 会报告必需检查的结果，JSON 的 `mergeable` 仍显示 `CONFLICTING`。检查失败退出 1。等待模式会将这个选项用于后续每次回读。

`pr-watch` 首次查询 PR、head、base 和合并状态。待定时按 `watch_interval_seconds` 核实同一 PR，默认 60 秒，范围为 60 至 3600 秒。`watch_readbacks` 记录额外回读次数。例如总时限 130 秒，间隔 60 秒，最多追加两次读取，查询本身也计时。提交变化返回 stale（退出 4），目标分支更新后发生冲突返回 conflict，合并状态仍待计算时普通模式返回 changed（退出 3）。可查看 `observed_base`、`observed_head`、`head_repository` 和 `mergeable`。

等待到期时设置 `watch_deadline_reached`。查询失败或超时保留未知结果。若 GitHub 拒绝访问，核实当前凭据，请仓库负责人或 App 管理员核对安装范围和失败操作所需的权限。限流时按 GitHub 给出的恢复时间处理。恢复前保留 PR 编号和原始回执。

由 `pull_request` 触发的必需 Actions 检查需要 Actions 读取权限。每次快照按 head 查询一次 PR 运行列表，核对实际运行的仓库、分支、提交、工作流、检查套件和尝试次数。共享 head 时，同仓可复用工作流须指明该 PR 的合并引用和当前合并 SHA。指向标签、分支或固定提交的依赖不提供合并证据。

没有合并引用时，源分支和提交须唯一对应该 PR，且匹配的运行创建时间不得早于 PR 创建时间。fork 运行的关联 PR 列表允许为空。PR 已合并、有实际合并提交且预合并提交为空时，也允许该列表为空。证据缺失或冲突时返回未知。

各工作流只采用对应 PR 的最新运行。重跑结束后，每次入选的尝试再查询一次作业列表。两种列表每页 100 条，沿用原有截止时间和输出上限。已为该 PR 提供过必需检查的工作流，其最新运行也须提供该检查。缺少该作业或重跑尚未完成时，即使其他工作流的同名作业成功，该检查仍待定，工具暂缓请求自动合并。共享 head 的检查待定时，即使首个必需作业尚未出现，工具也会暂缓请求自动合并。提交状态和其他 App 的检查无需查询 Actions。

`--protected-receipt` 从指定受保护分支读取必需检查，并在绿色结果前复核检查集合及分支保护指定的 App ID。可用 `--repository`、`--base`、`--timeout-seconds` 和 `--api-timeout-seconds` 指定本次查询。该模式输出单行 `PR_WATCH_RESULT`。全部必需检查成功返回 0，失败或冲突返回 1，关闭或 head 变化返回 4，证据不足、无必需检查返回 69，已观察到待定检查后到达等待截止时间返回 124。

`pr-watch --legacy-receipt` 供接受 GitHub 中性或跳过结论的旧调用方选择。它在指定 head 上接受 SUCCESS、NEUTRAL 和 SKIPPED，并复核受保护分支的完整必需集合。观察到其他 head 时沿用原时限和间隔继续核实。待定后到期返回 124。

`pr-merge-watch` 按配置间隔核对指定 PR。已合并时返回 0 并给出 `merge_commit`，关闭未合并返回 1。打开的 PR 即使检查全绿也继续等待。给出 `--head-sha` 时，提交不符返回 4。超时或回读失败返回 2，JSON 保留错误原因。`--no-deadline` 只取消总时限，每次 GitHub 回读仍使用 API 时限。

本地 `pr-merge-watch` 确认合入 GitHub 当前默认分支后，核对宿主仓库和 `.chrono-harness/worktree.json` 登记远端的拉取地址。匹配时在调用方检出根执行一次 `chrono-worktree sync-default --host-root ROOT`。可在 PR 配置中用 `worktree_program` 指定可执行文件。参数直接传递。在工作树配置中将 `sync_default_branch` 设为 `false` 可关闭。CI（`CI` 或 `GITHUB_ACTIONS` 非空）、未登记、仓库或分支不匹配、未确认合并时均不触发同步。

单独读取 `default_branch_sync` 的 `status` 和 `reason`。同步程序成功时返回其报告，保留可选的 `remote`、`branch`、`target` 和 `after`。程序缺失、超时、非零退出或报告无效时，同步报告失败，已确认的合并仍退出 0。同步沿用 API 时限和输出上限，保留子进程回执。未选装的宿主沿用原结果。

`pr-watch --until-terminal` 在待定时沿用原截止时间，遇到终态、提交变化或无法判定的结果时返回。缺省模式可在观察到进展后返回。

旧预览版 v0.1.0-alpha.1 使用 v2 配置与操作账本。升级时将配置改为 v3，删除 `state_directory`、`state_producer`，重新查询指定 PR。旧预览版及其原校验文件仍可从对应标签取得。

### 只有 Actions 运行编号时等待 PR 检查

普通 JSON 调用方可以给 `pr-watch` 指定 `--run ID`。从该 PR 对应的 Actions 运行链接获取编号。首次读取已得到 PR 终态时直接返回。待定时，复用下文的运行等待器核对仓库、运行编号、pull_request 事件、来源分支与期望提交，在同一时限内最多调用一次 `gh run watch`，按原尝试次数核对结束结果。

匹配的运行结束后，命令重新读取原 PR 的必需检查。JSON 的 `run` 保留运行观察，`outcome` 给出 PR 结论。其余检查尚未结束时返回 pending（退出 3），提交变化返回 stale（退出 4）。如果指定运行不匹配或等待中断，返回 unknown（退出 2）。此模式使用宿主的 `watch_interval_seconds`，不读标准输入，不与 `--until-terminal`、两种回执模式或 `--interval-seconds` 混用。

### 在本地查看 GitHub Actions 运行结果

从 Actions 运行页面取得 run ID。要核对某一次执行，给 GitHub CLI 指定仓库、run ID 和 attempt。以下示例用 Actions 读取权限查询运行及各作业的结论。

```sh
gh run view 46544716462 --attempt 1 -R the-omega-institute/trureturing \
  --json status,conclusion,jobs --jq '{status, conclusion, jobs: [.jobs[] | {name, conclusion}]}'
```

脚本或 LLM 可以调用一次 `chrono-pr run-watch --run ID --head-sha SHA` 等待 CI。命令先用 `gh run view` 核对提交。运行仍在进行时，它调用 `gh run watch` 阻塞等待，由 GitHub CLI 按 `watch_interval_seconds` 轮询（缺省 60 秒）。等待结束后按首次观察的 attempt 读取作业和步骤。已完成的运行在首次查询后直接返回。

输出为 `chrono-run-result/v1`。成功返回 `passed`（退出 0），CI 失败返回 `failed`（1），提交不符返回 `stale`（4）。总时限由 `watch_timeout_seconds` 控制。超时、GitHub CLI 报错或无法确认终态时返回 `unknown`（2），附已有快照和查询回执。

### 贡献队列与进程回收

贡献队列使用当前 GitHub CLI 凭据，只发送 GitHub.com GET 请求。组织成员需要能枚举所有管理员。全量快照将外部 issue 列入分诊，排除组织管理员的提交；传入 `--pr` 仅检查指定 PR。输出 `contribution-queue.v1`，分别列出有资格评审和仍需等待的 PR。候选在输出前复核保护规则、同一 head 的检查、PR 身份和管理员名单。权限不足或证据无效时返回错误快照并退出 2。

每次调用为 gh 建立专属进程组。启动器退出后，macOS 通过 kqueue、Linux 通过 pidfd 等候组内仍在工作的成员，包括已关闭标准流的成员。收到退出事件后重新核对组内成员，调用超时会取消原进程组。无法确认进程组已经结束时，该次请求返回 unknown。

## 构建、测试与证明

安装本仓固定的 Rust 工具链和 Verus `0.2026.12.06.d8ac11a`，运行 `mise exec -- ./check.sh`。所有测试、命令替身和证明根都位于本仓的 `crates/pr` 产品内。构建发行二进制使用 `cargo build --release --locked --manifest-path crates/pr/Cargo.toml`。

### 离线验收

安装包含离线验收入口的 chrono-pr 后，可在任意工作目录用它检查另一个已安装的版本。两个文件都可复制到没有 Cargo、没有网络的机器。命令在临时目录使用 Rust 的 gh 替身回放 50 个历史场景与 25 个边界场景，每个通过的场景占一行，全部通过后退出 0。

```sh
/absolute/path/to/verifier/chrono-pr verify-contribution-queue /absolute/path/to/product/chrono-pr
```

贡献队列 CLI 的离线契约随本产品的固定源码发行。开发者在源码检出中构建一次 Rust 驱动，再从任意工作目录给它传入独立安装的 chrono-pr 绝对路径。驱动内含 50 组历史回执和 25 组边界场景，在临时目录使用 Rust 的 gh 替身回放请求。

```sh
cargo build --locked --manifest-path crates/pr/Cargo.toml --example contribution-queue-contract
/absolute/path/to/target/debug/examples/contribution-queue-contract /absolute/path/to/chrono-pr
```

贡献队列的离线验收也支持原有 Python 命令。把本提交的 `crates/pr/tests/contribution_queue_contract/contract.py` 和相邻的 `historical.json` 放在同一目录，从任意工作目录运行。被测程序单独安装，传入其绝对路径。Linux x86_64 和 macOS arm64 的验收器随启动器分发，离线机器使用 CPython 3.7 或更新版本，并需要能执行临时文件的目录。

```sh
python3 -I -B /absolute/path/to/contract.py /absolute/path/to/chrono-pr
```

`contract.py` 是标准 Python zipapp。`launcher/__main__.py` 是可读的启动源码，按解释器平台加载 Rust 扩展。在没有对应原生扩展的平台上，启动器保留原参数诊断和平台错误。归档内的两个原生程序来自 [`v0.1.31-alpha.335`](https://github.com/chrono-harness/chrono-harness-pr/releases/tag/v0.1.31-alpha.335)，按该发行的 `SHA256SUMS` 核对。Rust 验收器使用调用方相邻的历史样本，逐场景输出结果，完成 75 个场景后退出 0。旧驱动的 `contract.py --mock-gh ...` 也由同一 Rust 程序执行。它从当前目录读取 `tape.json`，先追加 `calls.jsonl`，成功送出响应后追加 `delivered.jsonl`。启动脚本先核对对应平台解释器扩展的 SHA-256，再加载使用 CPython 稳定 ABI 的 Rust 程序。Rust 调用当前解释器的 argparse、zipfile、subprocess 和异常 API，先核对离线验证器摘要，再传递实参并处理收据。Verus 验证实际使用的模式、平台、摘要比较、收据选择、异常类型与原因链、退出码。

两平台分别使用 `cargo build --release --locked --manifest-path crates/pr/tests/contribution_queue_contract/launcher/Cargo.toml` 构建解释器扩展。将产物分别命名为 `launcher-macos-aarch64.abi3.so`、`launcher-linux-x86_64.abi3.so`，把各自 SHA-256 写入可读的 `launcher/__main__.py`。将两个扩展、两个已核对摘要的原生验证器和 `__main__.py` 平放在同一暂存目录，运行 `python3 -m zipapp --compress STAGE -o contract.py`。

## 预览和正式发布

`.chrono-harness/release.json` 登记本仓目标版本、二进制和来源检查。dev 的 push 检查通过后，Release 工作流在 macOS arm64 和 Linux x86_64 编译并运行程序，发布本次检查对应的预览标签、两个二进制和 SHA256SUMS。

从 v0.1 升级到 v0.2 的发布维护者，应为 `workflow_dispatch` 提供本仓已公开预览标签的 `preview` 字段。首次从源码包调用计划或发布命令时，先核对 `.github/release/mise.toml`，再运行 `mise trust .github/release/mise.toml`。`.github/release/plan.py` 和 `.github/release/publish.py` 使用这份固定发行器配方。

维护者在本仓选择已公开的预览标签，运行 `gh workflow run release.yml --ref dev -f preview="$PREVIEW_TAG"`。发行器核对标签的源码提交、本仓来源 CI、版本和公开资产摘要，将已验收的源码晋升到 main，使用该预览的原资产发布正式版。

正式版发布后，本仓更新 `component-actions/stable` 的安装配方。采用方自行选择版本、安装平台和验收时间，也可以使用自己仓库的 Dependabot 更新策略。

已公开资产不可覆盖。工作流重试会检查同一来源和现有资产，只有未完成的草稿可继续上传。发布策略只在本仓 GitHub Actions 使用。

在实现 PR 中更新本产品能力的行为、验收条件和前置依赖。可在组织入口运行 `mise exec -- chrono-spec list pr` 浏览本仓条款。[本产品规范](spec/catalog.zh-CN.json) · [SPEC 协议](https://github.com/chrono-harness/chrono-harness-main/blob/dev/spec/graph.zh-CN.md)
