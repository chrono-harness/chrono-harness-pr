# chrono-harness/chrono-harness-pr 工作说明

[English](CLAUDE.md) · [使用说明](.chrono-harness/USAGE.zh-CN.md)

组件的用途、开发仓库和示例见 [Chrono Harness 用户与开发者入口](https://github.com/chrono-harness/chrono-harness-main)。

`chrono-pr` 通过 GitHub CLI 打开 PR、查询指定提交、等待检查。每次远端查询都读取 GitHub。可用 `pr-reminders` 离线查看当前工作树里由本工具创建、仍待跟进的 PR。

## 本仓开发

产品位于 [`crates/pr`](crates/pr)。在仓库根目录运行 `mise exec -- ./check.sh` 执行本仓的检查。 本地和 GitHub 使用同一份 Git DELTA、证明根与原生测试登记。macOS 单元执行 PR 状态的生产与独立测试证明、原生 PR 行为和发布配置检查，Linux 单元验证进程组退出，汇总作业读取原件。

日常开发和 PR 使用 `dev`，正式版本从 `main` 发布。

首次检出时，在仓库根目录安装本仓选定的工具。

```sh
mise trust
mise run harness-setup
```

本仓选装的工具为 `cache`、`ci`、`distribution`、`harness`、`host-bootstrap`、`host-release`、`inputs`、`instructions`、`judge-ci`、`judge-cost`、`judge-filemap`、`judge-mixed`、`judge-projects`、`registration`、`judge-routes`、`judge-workflow`、`pr`、`test-git`、`worktree`、`verus`。

本仓安装选择保存在 `.chrono-harness/template-answers.yml`，版本和平台校验值保存在 `.config/mise/conf.d/chrono-harness.toml`。


本地检查原件的保留窗口和维护命令见 [.chrono-harness/USAGE.zh-CN.md](.chrono-harness/USAGE.zh-CN.md)。需要保留的报告和原件应在窗口内转存。



本仓使用自己的源码和业务检查。接入已有项目时，在本文件的生成块外写明项目职责、源码位置和本地验证命令。


## 基础指令

默认采用上游全部现有规则和以后新增的规则。`.chrono-harness/rules.json` 中的 `{"mode":"all"}` 表示全选。要屏蔽个别规则，在 all 模式设置 `exclude`。要只选几条，设置 `mode` 为 `only` 并填写 `include`。要关闭继承，使用 `{"mode":"off"}`。

本仓按英文生成根指南。开始任务时运行 `mise run harness-setup`，并重新阅读根指南。同步失败时保留原文。仓库补充说明写在生成区块外。



[同一版本的完整中文规则](https://github.com/chrono-harness/chrono-harness-instructions/blob/8ca5c8c09a47aeececce1a963678d4263520e0eb/rules.json) · [英文根指南](CLAUDE.md) · [中文来源说明](docs/licenses/methodology-attribution.zh-CN.md) · [English attribution](docs/licenses/methodology-attribution.md) · [Apache-2.0](docs/licenses/trureturing-Apache-2.0.txt)
