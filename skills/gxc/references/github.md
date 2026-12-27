# gxc GitHub 命令参考

这些命令通过本机 `gh`（GitHub CLI）取 JSON 或执行操作，需要已安装并登录 `gh`。除 `run` 外都支持 `--repo owner/repo`；不写 `--repo` 时 `gh` 会使用当前仓库上下文。

## workflow

列出工作流、查看详情、启用/停用或手动触发。

```bash
gxc workflow [--repo owner/repo]
gxc workflow --run <名字或文件> [--ref <分支/标签>] [--repo owner/repo]
gxc workflow --view <名字或文件> [--repo owner/repo]
gxc workflow --enable <名字或文件> [--repo owner/repo]
gxc workflow --disable <名字或文件> [--repo owner/repo]
```

- 不带操作时列出所有工作流及启用状态。
- `--run` 触发工作流，可配 `--ref`。
- `--view` 查看工作流详情。
- `--enable` / `--disable` 启用或停用。
- 一次只使用一个操作选项。

## runs

查看最近的工作流运行记录。

```bash
gxc runs [-n/--limit <条数>] [--repo owner/repo]
         [-w/--workflow <名字或文件>] [-b/--branch <分支>]
         [--status-filter <状态>] [--user <登录名>] [--event <事件>]
```

- 默认显示 10 条，显示状态图标、编号、标题、工作流、分支和结果。
- `--status-filter` 传给 `gh run list --status`，如 `completed`、`success`、`failure`、`in_progress`、`queued` 等。
- `--event` 如 `push`、`pull_request`、`workflow_dispatch`。
- `--watch` 不属于 runs；看单次运行实时状态用 `gxc run <编号> --watch`。

## run

查看某次运行的详情、日志或实时状态。

```bash
gxc run <编号> [--log] [--log-failed] [--job <任务>] [--watch]
```

- 默认输出结构化详情：状态、工作流、标题、分支、链接、任务列表（带任务编号）。
- `--log`：直接流式打印完整日志。
- `--log-failed`：只打印失败步骤日志（和 `--log` 互斥）。
- `--job <任务>`：指定任务；与 `--log`/`--log-failed` 同用时把 `--job` 传给 `gh run view`，单独使用时会查看该任务详情。
- `--watch`：执行 `gh run watch <编号> --exit-status`，持续刷新并根据结果返回状态；非交互环境慎用。
- `run` 没有 `--repo` 参数，需在对应仓库目录下运行或依赖 `gh` 当前上下文。

## pr

列出拉取请求。

```bash
gxc pr [--repo owner/repo] [-n/--limit <条数>]
       [--state open|closed|merged|all]
       [--author <登录名>] [-l/--label <标签>] [--base <目标分支>]
```

- 默认 `--state open`，显示 10 条。
- `--author`、`--label`、`--base` 分别对应 `gh pr list` 的同名筛选。
- 输出编号、标题、作者、源分支和状态。

## issue

列出议题。

```bash
gxc issue [--repo owner/repo] [-n/--limit <条数>]
          [--state open|closed|all]
          [--author <登录名>] [-l/--label <标签>]
          [--assignee <登录名>]
```

- 默认 `--state open`，显示 10 条。
- 输出编号、标题、作者、状态和标签。

## release

列出发布版本。

```bash
gxc release [--repo owner/repo] [-n/--limit <条数>]
            [--exclude-drafts] [--exclude-prereleases]
            [--order asc|desc]
```

- 默认显示 5 条。
- `--exclude-drafts`：排除草稿版本。
- `--exclude-prereleases`：排除预发布版本。
- `--order`：排序方向 `asc` 或 `desc`。
- 输出会标记“正式版”或“预发布”，并显示标签、名称和日期。

## 快照示例

```bash
gxc workflow --repo FLT18355/gitx-tui
gxc workflow --run Release --ref main --repo FLT18355/gitx-tui
gxc runs -n 5 --repo FLT18355/gitx-tui --workflow Release --branch main
gxc run 51907050892 --log-failed
gxc pr --repo FLT18355/gitx-tui --state all --author FLT18355
gxc issue --repo FLT18355/gitx-tui --label bug --assignee FLT18355
gxc release --repo FLT18355/gitx-tui --exclude-prereleases --order desc -n 3
```
