# chrono-harness-pr 使用说明

[English](USAGE.md) · [产品指南](../README.zh-CN.md) · [中文规则入口](../CLAUDE.zh-CN.md) · [中文规范](../spec/catalog.zh-CN.json)

## 安装与更新

组件的用途、开发仓库和示例见 [Chrono Harness 用户与开发者入口](https://github.com/chrono-harness/chrono-harness-main)。

`chrono-pr` 通过 GitHub CLI 打开 PR、查询指定提交、等待检查。每次远端查询都读取 GitHub。可用 `pr-reminders` 离线查看当前工作树里由本工具创建、仍待跟进的 PR。

开发分支为 `dev`。日常 PR 合入开发分支，正式版从 `main` 发布。

首次检出运行 `mise trust` 和 `mise run harness-setup`。每次普通安装都会为各个已选 Chrono 命令解析最新公开正式版，分支、标签和 detached HEAD 适用相同规则。[安装请求](installer/request.json)由[模板答案](template-answers.yml)生成，生成时可用 `tool_versions` 为单个工具指定例外。临时运行 `CHRONO_TOOL_CHANNEL=preview mise run harness-setup` 可改用最新测试版，也可以把 `preview` 换成 `stable` 或精确的 `v` 标签。再次运行普通安装即可恢复本仓选择。

mise 从 `.chrono-harness/state/tool-selection/versions.toml` 读取版本和平台摘要，缺少选择时读取[固定配方](../.config/mise/conf.d/chrono-harness.toml)。本地检查调用[登记的安装脚本](ci/install.sh)链接工具，再运行 `.chrono-harness/bin/chrono-harness check`。CI 通过依赖更新 PR 升级[固定 Action](ci/fixed-components/action.yml)，其余检查工具使用固定配方。原生测试从候选源码构建程序。

根 [CLAUDE.md](../CLAUDE.md) 包含本仓接纳的基础指令全文。规则选择在 `.chrono-harness/rules.json`。开始任务时运行 `mise run harness-setup` 刷新根指南，成功后重新阅读本仓的 `AGENTS.md` 或 `CLAUDE.md`。仓库追加说明见根 `CLAUDE.md`。

## 保留与回收

本地检查使用 runner 登记的原件供单元报告、汇总和排错读取。保留期限由本仓 `.chrono-harness/retention.json` 决定，初始窗口为 24 小时。首次启用时运行 `mise run harness-setup` 初始化缺失的策略，并将该文件提交到本仓。以后由宿主管理，切换模板选项时仍可供其他生产者使用。需要长期使用的报告和原件应在窗口内复制到持久存储。维护回收已经到期且引用已释放的原件。启用前生成的未登记文件由原生产者负责。

本仓选择下列成功的本地完整检查报告。到期后，runner 会核对读者和交接义务，再释放报告的固定路径和引用。

- `.chrono-harness/state/collection/check.json`

原生检查入口用 `chrono-host-bootstrap native-scratch run PROGRAM [ARG ...]` 启动编译或测试。子程序从 `CHRONO_NATIVE_SCRATCH` 取得本次专用目录。成功且读者退出后即可回收；失败或中断的目录保留 86400 秒，仍持租约时继续保全。需要留存的诊断应在窗口内转存并核对摘要。

运行 `mise run harness-maintain-checks` 可执行一轮本仓已选的维护。宿主已将此命令接入事件维护服务时，业务事件唤醒服务，由持有协调者独占租约的进程调用它。模板只生成这条命令。保留期届满且读者已释放的产物，由下一次成功处理该目录的维护轮次回收。长期没有事件或显式维护时，已到期的产物会继续占用磁盘。

需要核对某个 PR 时，运行 `mise exec -- chrono-pr pr-status --pr NUMBER --head-sha SHA` 查询 GitHub。自 v0.2.1 起，PR 操作会在标准错误附带同仓其他本地待办。普通任务无需查询提醒。

## 本仓验证

产品位于 [`crates/pr`](../crates/pr)。在仓库根目录运行 `mise exec -- ./check.sh` 执行本仓的检查。 本地和 GitHub 使用同一份 Git DELTA、证明根与原生测试登记。macOS 单元执行 PR 状态的生产与独立测试证明、原生 PR 行为和发布配置检查，Linux 单元验证进程组退出，汇总作业读取原件。

CLI 把 File::write 实际返回的字节数或系统错误交给 write_step。它假设成功计数不超过传入的剩余切片，Interrupted 由 Rust 的 io::ErrorKind 识别。继续时偏移严格增加，完整写入才刷新，刷新失败保留已写总数。复制文件描述符、写入或刷新失败时以 2 退出，错误事件包含业务退出码和实际发布字节数。生产根与独立预期共同编译 CLI 的判断源码。系统调用是否成功以及错误诊断能否写入 stderr 由实际文件描述符决定。

关联目录维护的部署测试由 serde_json 和 sha2 提供实际登记字段和脚本摘要。Verus 核验判定只接受指定目录、程序、空参数及已测脚本摘要。独立 sh 测试使用命令替身执行真实脚本。服务与生产者在运行时核对租约和期限。

PR 快照通过 `serde_json::Value::pointer` 读取 GitHub GraphQL 指定路径，并通过 `Value::as_str` 取得原字符串。缺失、null 和非字符串字段都交给 `snapshot_branch_oids` 作为缺失值。活动字段的选择、SHA 校验和错误顺序由该函数证明。`pr-status` 和 `pr-watch` 使用选出的提交，独立证明根和 gh 替身共同验收这条路径。

快照证明读取 GraphQL 解码后的字段、布尔值、ID 和数组。JSON 语法及重复成员由 `serde_json` 和 `json_syntax` 读取。Rust 的有序集合将 ID 排成唯一序列，映射按原 ID 查找 suite，Verus 核对各套 latest 集合及其成员所属的 suite。配置中的必需检查按原顺序输出，缺项和失败的优先级由同源折叠决定。Verus 核实下一次等待不超出剩余预算。系统时钟与 gh 响应由外部提供。

`pr-status`、`pr-open` 和 `pr-watch` 共用检查上下文判定。有序集合和映射的查找返回在当前观察中已经登记的值。JSON 适配器区分显式 null 和缺失或其他类型的 conclusion。同源判定保留重复编号、待定 conclusion、suite 提交和 latest 集合拒绝的先后顺序。

`pr-open` 在已证明的命令回复类型判定之后读取创建回执。Rust 标准库的 `str::from_utf8` 提供有效 UTF-8 或解码失败，`str::trim` 按 Unicode White_Space 去除两端字符。适配器将该观察和配置仓库的原字节交给 `creation_number`。生产与独立预期证明根绑定 HTTPS 主机、配置仓库、`/pull/` 路径和 ASCII 十进制编号。只有回执返回合法编号才登记提醒，再按编号查询 GitHub。原子进程状态和原输出字节仍随命令回执返回。

## 模板语言

直接阅读另一种语言可用页首链接。要切换模板的项目语言，在干净的工作区运行以下命令选择英文或简体中文。将生成文件和答案一起提交。

```sh
uvx --from copier==9.19.1 copier update --vcs-ref :current: --answers-file .chrono-harness/template-answers.yml --skip-answered --ask language
```

## 工作树自动维护

在主检出运行 `mise run harness-setup` 会安装[固定版本](maintenance-worker.toml)的维护程序，每两小时检查一次[本仓登记](cleanup.json)。关联工作树连续闲置六小时后，维护程序核对使用者并先保全源码。原分支保持不变。未解除保护的目录继续保留。需要恢复时按[工作树恢复说明](https://github.com/chrono-harness/chrono-harness-worktree/blob/v0.1.36/README.md#到期工作树在哪一轮进入清理)读取回执中的原提交、暂存和工作区引用。

在 macOS arm64 和 Linux x86_64 上，先安装 Worktree 0.5.0 或更新版本，再启用 [worktree.json](worktree.json) 的 `linked_scratch_maintenance`。任务交接后，维护程序持独占租约运行[主检出脚本](maintain-linked.sh)。脚本按主检出选版摘要核验 Host Bootstrap，带着继承的锁描述符在关联工作树调用生产者。Host Bootstrap 核对归属、租约和末次写入后 86400 秒保留期，再回收 `target/native-checks` 下符合条件的目录。请在此期限内转存仍需使用的诊断。关联维护结果可查工作器原始回执。此操作不处置报告原件，与 `mise run harness-maintain-checks` 相互独立。回退旧版工作器前需先撤下该登记。

CI 和关联检出跳过安装。`CHRONO_WORKTREE_TIMER=off mise run harness-setup` 只跳过本次安装。停用已有服务请从主检出执行 `mise exec -- chrono-worktree host-maintenance-uninstall --host-root . --label-prefix chrono.worktree`。
