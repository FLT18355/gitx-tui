---
name: gxc
description: "使用带加速的 gxc CLI 完成 git 与 GitHub 操作，包括克隆、提交、分支、标签、合并、变基、stash、PR/Issue/Release 查询、工作流管理、带断点续传的下载，以及面向 AI/脚本的 --json 机器输出。当用户要求使用 gxc、需要加速的 git/GitHub 操作、机器可读结果或无人值守执行时使用。"
---

# gxc CLI 技能

`gxc` 是 `packages/cli` 编译出的命令行工具，是第一版带加速的 git/GitHub 小帮手。所有输出是中文、带 Catppuccin 配色和 nerd font 图标；出错时返回非零退出码（`1` 操作失败，`2` 参数错误）。

## 何时使用

- 用户明确说“用 gxc”或要求执行 `gxc` 子命令。
- 需要克隆 GitHub 仓库、拉取/推送、查看状态/日志/差异、分支/标签/合并/变基/stash 等常用 git 操作。
- 需要查看或触发 GitHub workflow、runs、PR、issue、release。
- 需要加速下载 GitHub 仓库源码、普通 HTTP 文件，或交互选择下载某个仓库的 Release 资产。
- 普通本地 git 操作也可以直接用 `git`；但用户要求 gxc 相关能力时优先用 `gxc`，并把实际执行结果反馈给用户。

## 首先确认调用方式

如果 `gxc` 已安装，直接调用：

```bash
gxc --help
gxc <子命令> -h
```

如果当前在 gitx-tui 仓库里还没构建或没有安装，使用：

```bash
cargo build -p gxc
./target/debug/gxc --help
```

或通过 `cargo run -q -p gxc -- <参数>`。不确定某个选项时，先运行 `gxc <子命令> -h` 查看当前帮助，不要凭记忆猜参数。

## 核心规则

1. **仓库操作依赖当前目录**：除 `init` / `clone` 外，本地 git 命令都在当前目录所属仓库里执行。执行前先 `cd` 到目标仓库，或确认运行环境的工作目录正确。
2. **全局选项**：`--no-proxy` 可以放在任意位置，禁用 GitHub 加速；`-h/--help` 和 `-V/--version` 在顶层和子命令都可用。子命令支持前缀简写，例如 `gxc stat`；也有一批短别名，例如 `st`/`status`、`ci`/`commit`、`cl`/`clone`、`sw`/`switch`、`tg`/`tag`、`dl`/`download`、`ig`/`ignore`、`cfg`/`config`、`ud`/`undo`、`dc`/`discard`、`sq`/`squash`。
3. **commit 默认会自动暂存全部改动**：`gxc commit -m "..."` 等价于先 `git add -A` 再提交；想只提交暂存区加 `--no-add`，想只提交指定路径在最后写路径。`--fixup <提交>` / `--squash <提交>` 可以生成 autosquash 提交，`--reset-author` / `--date` / `--no-edit` 用来微调。
4. **历史管理命令**：`gxc undo` 软撤销最近提交并保留改动；`gxc discard` 丢弃最近提交（`--keep` 保留改动、`--all` 清空全部历史、`--backup` 先留备份分支）；`gxc squash -n <条数>` 把最近几条提交压成一个。会丢改动或清历史的操作默认要确认，脚本里加 `--force` 才会直接执行。
5. **直接克隆**：`gxc owner/repo [目录]` 等价于 `gxc clone owner/repo [目录]`，也接受 GitHub 链接和本地路径；后面可跟 `--depth <层数>`、`-b <分支>`、`--no-proxy`。
6. **.gitignore 管理**：`gxc ignore` 列模板，`gxc ignore add rust node` 追加到仓库根目录的 `.gitignore`，已有内容不会被覆盖；`gxc ignore remove <模板>` 只删 gxc 加的模板块。自定义模板放在 `~/.config/gitx-tui/gitignores/<名字>`（也认 `<名字>.gitignore`），可用 `gxc ignore new <名字>` 建骨架。
7. **加速与回退**：`clone` 会优先走 `~/.config/gitx-tui/config.toml` 里的 `[network].proxy`（默认 `https://v4.gh-proxy.org`，也可用环境变量 `GXC_PROXY` 覆盖），失败自动回退直连；`pull`、`fetch` 只对 GitHub remote 走加速，失败也会回退直连。`origin` 最终指回干净的 GitHub 地址。`[cli].no_proxy = true` 可让 gxc 默认直连。
8. **非交互场景避开选择菜单**：`download --release` 不带 `--tag`/`--latest`/`--asset` 时需要真实 TTY 并会上下选择；脚本或非交互环境请用 `--tag <标签>` 或 `--latest`，再配 `--asset <文件名>`。`rebase -i`、`restore -p`、`commit -e`、`run --watch`、`run --log` 等也可能交互或持续输出，调用前要考虑环境。
9. **GitHub 命令依赖 `gh`**：`workflow`、`runs`、`run`、`pr`、`issue`、`release` 和 `download --release` 通过 `gh` 取数据/操作，需要本机已安装并登录 `gh`。除 `run` 外都支持 `--repo owner/repo`；`run` 默认使用当前仓库上下文。
10. **下载功能**：普通链接、仓库源码 zip、Release 资产都能下；`--release --list` 看版本和文件，`--release --latest` 选最新正式版，`--include-prereleases` 连预发布一起看，`--extract` 自动解压 zip/tar.*，`--name` 换保存文件名，`--proxy` 单次覆盖加速镜像。下载使用 `.part` 临时文件和 HTTP Range 断点续传；目标已存在会拒绝覆盖，需要 `--force`；想忽略旧 `.part` 从零开始加 `--restart`。
11. **不要假装成功**：如果命令报错，检查 stderr 和退出码；遇到冲突（`merge`/`rebase`/`cherry-pick`/`revert`）先解决冲突，再使用对应的 `--continue` / `--abort` / `--skip`，不要盲目强推。
12. **配置用 `gxc config` 管理**：配置文件按 `[network]`、`[cache.ttl]`、`[tui]`、`[search]`、`[release.defaults]`、`[paths]`、`[cli]`、`[cli.download]` 分区；支持 `path`、`show`、`list`、`get`、`set`、`reset`、`edit`，键名大小写不敏感，旧版平铺键会自动兼容迁移。置顶仓库、最近访问、搜索历史和下载记录属于运行状态，住在 `~/.cache/gitx-tui/state.toml`，不再写进 config.toml 喵~
13. **环境不确定先自检**：`gxc doctor` 会检查 git、gh 登录、配置和当前仓库，并给出下一步提示。
14. **AI / 脚本优先机器模式**：需要解析结果时加 `--json`，需要无人值守时加 `--no-input`；JSON 成功信封是 `{"ok":true,"data":...}`，失败是 `{"ok":false,"error":...}`。

## 常用速查

| 需求 | 命令 |
| --- | --- |
| 看全部命令帮助 | `gxc --help` / `gxc <命令> -h` |
| 克隆仓库（走加速） | `gxc clone owner/repo [目录]` / `gxc owner/repo` |
| 看仓库状态 | `gxc status`、`gxc status -s`、`gxc status --staged` |
| 自动暂存并提交全部 | `gxc commit -m "feat: ..."` |
| 只提交已暂存改动 | `gxc commit -m "..." --no-add` |
| 撤销最近提交（保留改动） | `gxc undo` / `gxc undo -n 3` |
| 丢弃提交历史 | `gxc discard` / `gxc discard --keep -n 2` / `gxc discard --all --backup` |
| 压提交 | `gxc squash -n 3 -m "feat: ..."` |
| .gitignore 模板 | `gxc ignore list`、`gxc ignore add rust node`、`gxc ignore new my-rules` |
| 项目小名片 | `gxc about` |
| 查看最近提交 | `gxc log -n 10 --decorate` |
| 看差异 | `gxc diff`、`gxc diff --staged --stat` |
| 分支列表/新建/切换 | `gxc branch`、`gxc branch dev`、`gxc switch dev` |
| 拉取/推送/同步 | `gxc pull --rebase`、`gxc push`、`gxc fetch --prune` |
| 标签 | `gxc tag v1.0.0 -m "release"`、`gxc tag v1.0.0 --push`、`gxc tag -n 5` |
| 暂存改动 | `gxc stash`、`gxc stash pop`、`gxc stash list` |
| GitHub 工作流/运行记录 | `gxc workflow --repo owner/repo`、`gxc runs -n 10 --repo owner/repo` |
| PR / Issue / Release | `gxc pr --repo owner/repo`、`gxc issue --repo owner/repo`、`gxc release --repo owner/repo` |
| 下载文件/源码 | `gxc download <URL>`、`gxc download owner/repo -o dir/` |
| 列 Release / 最新版 | `gxc download owner/repo --release --list`、`gxc download owner/repo --release --latest` |
| 下载 Release 资产 | `gxc download owner/repo --release --tag v1.0.0 --asset file.tar.gz -o dir/` |
| 查看/修改 gxc 配置 | `gxc config list`、`gxc config get network.proxy`、`gxc config set cli.download.resume off` |
| 环境自检 | `gxc doctor` |
| AI / 脚本 JSON 输出 | `gxc --json status`、`gxc --json help` |
| 无人值守 | `gxc --no-input --json clone owner/repo` |

## 按需读取详细参考

详细选项和示例拆在以下文件里，涉及对应任务时再读取，避免一次性塞满上下文：

- `references/git-local.md`：`init`、`add`、`commit`、`undo`、`discard`、`squash`、`status`、`log`、`diff`、`branch`、`switch`、`show`、`restore`、`reset`、`stash`、`rm`、`mv`、`revert`、`cherry-pick`。
- `references/git-remote.md`：`clone`、`remote`、`fetch`、`pull`、`push`、`merge`、`rebase`、`tag`。
- `references/github.md`：`workflow`、`runs`、`run`、`pr`、`issue`、`release`。
- `references/download.md`：`download` 的文件、仓库源码、Release 交互/非交互选择、断点续传和覆盖策略。
- `references/config.md`：`gxc config` 的完整命令、所有配置键、默认值和旧配置兼容规则。
- `references/ai.md`：`--json` / `--no-input` / `--no-color`、JSON 信封、支持 JSON 的命令和 AI 推荐流程。

## 典型协作流程

- **从 GitHub 拉代码并提交**：`gxc clone owner/repo` -> `cd repo` -> 修改文件 -> `gxc status` / `gxc diff` -> `gxc commit -m "type: ..."` -> `gxc push`。
- **同步远端**：`gxc fetch --prune` -> `gxc status` 看 ahead/behind -> `gxc pull --rebase` 或 `gxc pull --ff-only`；有本地脏改动可加 `--autostash`。
- **发布前检查**：`gxc tag -l`、`gxc release --exclude-prereleases -n 5`、`gxc runs -n 10`，需要触发工作流用 `gxc workflow --run <名字> --ref <分支>`。
- **下载 Release**：先 `gxc release --repo owner/repo` 确认标签；脚本用 `gxc download owner/repo --release --tag <标签> --asset <文件名>`；需要人工选择时在 TTY 下运行 `gxc download owner/repo --release`。

提交信息遵循 Conventional Commits（`feat:`、`fix:`、`docs:`、`chore:` 等），与仓库习惯保持一致。
