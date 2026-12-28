# gxc 远端与仓库同步命令参考

## clone

克隆仓库，默认优先走加速镜像，失败自动回退直连。

```bash
gxc clone <owner/repo | GitHub链接 | 本地路径> [目录]
          [-b/--branch <分支>] [--depth <层数>] [--recurse-submodules]
          [--single-branch] [--bare]
```

- 支持 `owner/repo`、`https://github.com/...`、`git@github.com:...`、普通 URL、本地路径、`file://`、绝对/相对路径和 `~/`。
- 不写目录时：若配置了 `[cli] clone_dir` 就克隆到该目录下的仓库名，否则克隆到当前目录下的仓库名。
- 目标目录已存在且非空会报错。
- 加速只对 `https://github.com/` 生效；代理来自 `GXC_PROXY` 环境变量或 `~/.config/gitx-tui/config.toml` 的 `proxy`（默认 `https://v4.gh-proxy.org`）。
- 镜像克隆失败后会清理并改用直连；克隆成功后会把 `origin` 改回原始 GitHub 地址。
- 全局 `--no-proxy` 可跳过加速。
- 本地路径没有 `://` 但也支持；`--bare` 创建裸仓库。

示例：
```bash
gxc clone ratatui/ratatui
gxc clone FLT18355/gitx-tui ~/code/gitx-tui
gxc clone owner/repo --branch dev --depth 1
gxc clone owner/repo --single-branch --recurse-submodules
gxc clone https://github.com/owner/repo.git --bare
```

## remote

查看或管理远端。

```bash
gxc remote                         # 列出远端
gxc remote add <名字> <地址>
gxc remote remove <名字>
gxc remote set-url <名字> <新地址>
```

## fetch

拉取远端更新但不合并。GitHub 地址会自动尝试加速，失败回退直连。

```bash
gxc fetch [remote] [--prune] [--all] [--tags] [--depth <n>]
          [-f/--force] [--dry-run] [--unshallow]
```

- `--prune`：清理远端已删除的引用。
- `--all`：所有远端；`--tags`：拉标签。
- `--depth <n>`：浅拉取深度。
- `-f/--force`：强制更新引用。
- `--dry-run`：演习；`--unshallow`：把浅克隆展开为完整仓库。

## pull

拉取并整合当前分支的上游。当前分支远端是 `https://github.com/` 时 fetch 会走加速，失败回退直连（有冲突时不会二次强行拉取）。

```bash
gxc pull [--rebase | --ff-only] [--autostash] [--prune]
```

- `--rebase`：用变基方式整合。
- `--ff-only`：只允许快进合并，和 `--rebase` 互斥。
- `--autostash`：拉取前自动收起本地改动，拉完再恢复。
- `--prune`：顺带清理远端已删分支引用。

## push

推送当前分支或指定分支/标签。

```bash
gxc push [remote] [branch] [-u/--set-upstream] [--tags]
         [-f/--force] [--dry-run] [--delete] [--atomic] [--follow-tags]
```

- 不带参数时：有上游就推当前分支到上游；没有上游自动 `-u origin <当前分支>`。
- `-u/--set-upstream`：设置上游。
- `--tags`：推送所有标签（此时 `remote` 默认 `origin`）。
- `-f/--force`：使用 `--force-with-lease` 安全强推。
- `--dry-run`：只演习。
- `--delete`：删除远端分支，建议写清 `gxc push <remote> <branch> --delete` 或 `gxc push --delete <remote> <branch>`；如果只给一个位置参数会被当作 remote，建议始终写明远端和分支。
- `--atomic`：原子推送。
- `--follow-tags`：顺便推送相关标签。

示例：
```bash
gxc push
gxc push -u origin main
gxc push -f origin feat
gxc push --tags
gxc push origin old-branch --delete
gxc push origin main --atomic --dry-run
```

## merge

合并分支，或继续/中止未完成的合并。

```bash
gxc merge <分支> [--no-ff] [--squash] [-m/--message <说明>]
          [--no-commit] [--allow-unrelated]
gxc merge --abort | --continue
```

- `--no-ff`：总是生成合并提交。
- `--squash`：压缩为一次改动，不自动提交。
- `-m`：合并提交说明。
- `--no-commit`：合并后停在提交前。
- `--allow-unrelated`：允许合并没有共同历史的分支。
- 冲突时解决后用 `gxc merge --continue`；放弃用 `gxc merge --abort`。

## rebase

变基，或处理冲突中的变基。

```bash
gxc rebase <上游> [--onto <新基底>] [--autostash] [-i/--interactive] [--autosquash]
gxc rebase --continue | --abort | --skip
```

- `-i/--interactive`：交互式变基，需要上游并会打开编辑器；非交互环境不要用。
- `--autosquash`：配合 `-i`，自动把 `fixup!` / `squash!` 提交排到目标后面。
- `--onto <新基底>`：把提交搬到另一个基底上。
- `--autostash`：变基前自动收起本地改动。
- 冲突解决后 `gxc rebase --continue`，放弃 `--abort`，跳过当前提交 `--skip`。

## tag

查看、创建、删除、筛选或推送标签。

```bash
gxc tag [-n/--limit <数量>] [--sort <关键字>]
gxc tag [名字] [-m/--message <说明>] [-f/--force]
gxc tag -d/--delete <名字>
gxc tag -l/--list [模式]
gxc tag [--contains <提交>] [--points-at <提交>] [--merged <提交>]
gxc tag --remote [远端]
gxc tag <名字> [--push] [--push-remote <远端>]
```

- 无参数：列出本地标签，默认 `--sort=-creatordate`，显示日期和说明；`-n/--limit` 只看前几个，`--remote` 也支持这个限制喵~
- `-l/--list [模式]`：按模式筛选（如 `'v0.2*'`）；不写模式也列出全部。
- `--contains <提交>`：只看包含某提交的标签；`--points-at`：只看指向某个对象的标签；`--merged <提交>`：只看已合并进某提交的标签。
- `--remote [远端]`：列出远端标签，远端默认 `origin`。
- 创建带 `-m` 的为附注标签；没有 `-m` 为轻量标签；`-f` 覆盖已有标签。
- `--push` 推到 `origin`；`--push-remote <远端>` 指定远端并推送；两者都会在创建后推送。
- `-d/--delete` 删除本地标签。

示例：
```bash
gxc tag
gxc tag -n 5
gxc tag --remote -n 3
gxc tag -l 'v1.*'
gxc tag v1.2.0 -m "release 1.2.0"
gxc tag v1.2.0 --push-remote upstream
gxc tag --points-at HEAD
gxc tag --merged HEAD
gxc tag --remote origin
```
