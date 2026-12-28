# gxc 本地 git 命令参考

以下命令默认在当前目录所属 git 仓库执行。详细选项以 `gxc <命令> -h` 为准。

## init

初始化仓库，可指定目录。

```bash
gxc init [目录] [--bare] [-b/--initial-branch <名字>]
```

示例：`gxc init -b main demo`、`gxc init --bare bare.git`。

## add

把文件改动放进暂存区。

```bash
gxc add [路径...] [-A/--all] [-u/--update] [-n/--dry-run] [-f/--force]
```

- 默认暂存当前目录`.`；写路径则只暂存指定路径。
- `-A/--all`：连删除一起暂存。
- `-u/--update`：只暂存已跟踪文件。
- `-n/--dry-run`：只演习，不修改暂存区。
- `-f/--force`：连被忽略的文件也加入。

## commit

提交改动。默认先自动 `git add -A` 再提交，无需先 `gxc add`。

```bash
gxc commit -m "说明" [路径...] [选项]
```

选项：
- `-m/--message <说明>`：提交说明；不写可能打开编辑器。
- `-a/--all`：给 git 传 `-a`（已跟踪文件）。
- `--amend`：修改上一次提交。
- `--allow-empty`：允许空提交。
- `-s/--signoff`：加 `Signed-off-by`。
- `--push`：提交成功后自动推送当前分支。
- `--no-add`：不自动暂存，只提交暂存区已有内容。
- `--author <名字 <邮箱>>`：指定作者。
- `--no-verify`：跳过提交钩子。
- `-e/--edit`：打开编辑器编辑提交说明。
- `--fixup <提交>` / `--squash <提交>`：创建 `fixup!` / `squash!` 提交，之后配合交互式 rebase autosquash。
- `--reset-author`：把作者改回当前 git 身份。
- `--date <DATE>`：覆盖提交时间。
- `--no-edit`：修改说明时不打开编辑器。
- 末尾写 `paths...` 时，只自动暂存并提交这些路径。

示例：
```bash
gxc commit -m "feat: add download command"
gxc commit -m "fix: ..." src/main.rs Cargo.toml
gxc commit -m "chore: ..." --no-add
gxc commit -m "feat: ..." -s --push
gxc commit --amend --no-edit
gxc commit --reset-author --no-edit
gxc commit --fixup HEAD~2
```

## undo

撤销最近几次提交，默认只动提交、把改动留在暂存区（`reset --soft`）。

```bash
gxc undo [-n/--count <条数>] [--hard] [-f/--force]
```

- 默认撤销 1 条，`-n 3` 撤销最近 3 条。
- `--hard` 连工作区改动一起丢掉，会先问确认。
- `-f/--force` 跳过确认，给脚本用。
- 不能撤销到空历史之外：至少留一条根提交。

## discard

丢弃提交历史，比 `undo` 更狠一点喵~

```bash
gxc discard [-n/--count <条数>] [--keep] [--backup] [-f/--force]
gxc discard --all [-m/--message <说明>] [--backup] [-f/--force]
```

- 默认 `reset --hard HEAD~1`：提交和改动都丢掉。
- `--keep`：`reset --mixed`，提交记录丢掉，改动留在工作区。
- `--all`：把当前文件快照变成全新的初始提交，旧历史全部断开。
- `--message <说明>`：`--all` 时新初始提交的说明（默认 `chore: 从当前快照重新开始`）。
- `--backup`：动手前先建一条 `gxc-backup-<时间戳>` 分支指向旧 HEAD。
- `-f/--force`：跳过确认；`--no-input` 下不带 `--force` 会直接报错。

示例：
```bash
gxc discard --keep -n 2
gxc discard --all --backup --message "chore: 新起点"
gxc --no-input --json discard --all --force
```

## squash

把最近几次提交压成一个（`reset --soft` + 重新提交），要求暂存区干净。

```bash
gxc squash [-n/--count <条数>] [-m/--message <说明>] [--no-edit]
```

- 默认压缩最近 2 条，至少 2 条。
- `-m` 指定新的提交说明；不写会用原来的 subject 合并，并在 TTY 下打开编辑器。
- `--no-edit` 不打开编辑器。
- 已经 push 过的提交压缩后通常需要 `gxc push --force`（带 `--force-with-lease`）。

## status

查看工作区状态，默认分组显示暂存/未暂存/未跟踪/已忽略文件。

```bash
gxc status [-s/--short] [--ignored] [--staged] [--unstaged]
```

- `-s/--short`（别名 `--porcelain`）：紧凑输出。
- `--ignored`：同时列出被忽略文件。
- `--staged` / `--unstaged`：只看某一边的改动，两者互斥。

## log

查看提交历史。

```bash
gxc log [-n/--limit <条数>] [--all] [--author <作者>] [--grep <关键字>]
        [--since <日期>] [--reverse] [--merges] [--no-merges] [--decorate]
```

- 默认显示 10 条。
- `--all` 看所有分支；`--author`/`--grep` 过滤。
- `--since` 看某个时间之后；`--reverse` 旧到新。
- `--merges` 只看合并提交，和 `--no-merges` 互斥。
- `--decorate` 显示分支/标签小牌子。

## diff

查看工作区或暂存区差异。

```bash
gxc diff [--staged/--cached] [--stat] [--name-only | --name-status]
         [--check] [-w/--ignore-space] [路径...]
```

- `--staged` / `--cached`：看已暂存改动。
- `--stat`：统计；`--name-only` 只列文件名；`--name-status` 带 A/M/D 状态（和 `--name-only` 互斥）。
- `--check`：检查空白字符错误。
- `-w/--ignore-space`：忽略空白差异。

## branch

查看、创建、删除、重命名分支。

```bash
gxc branch [名字] [-d/--delete | -D/--delete-force] [-f/--force]
           [--all | -r/--remote] [--merged | --no-merged] [--contains <提交>]
           [-m/--move <新名字>]
```

- 无参数：列出本地分支（`--all` 含远端，`-r` 只看远端）。
- `gxc branch <名字>`：新建分支；`-f/--force` 强制创建。
- `gxc branch -d <名字>`：删除；`-f` 或 `-D/--delete-force` 强制删除。
- 重命名：`gxc branch -m <新名字>` 改当前分支，或 `gxc branch <旧名> -m <新名字>`。
- `--merged` / `--no-merged`：按是否合并筛选。
- `--contains <提交>`：只看包含某提交的分支。

## switch

切换分支。

```bash
gxc switch <分支> [-c/--create] [--detach] [--discard-changes] [--track]
```

- `-c/--create`：新建分支再切过去。
- `--detach`：切到游离 HEAD。
- `--discard-changes`：丢弃本地改动。
- `--track`：跟踪远端同名分支；会自动查找远端引用，`gxc switch feat --track` 会创建/切换 `feat` 并跟踪对应远端分支。

## show

查看某次提交或对象详情。

```bash
gxc show [对象] [--stat] [--name-only | --name-status] [--no-patch] [--summary]
```

- 对象默认 `HEAD`。
- `--no-patch` 不显示补丁内容，可与 `--stat`/`--summary` 组合查看概要。

## restore

把文件恢复到某次提交或暂存区的状态。

```bash
gxc restore <路径...> [-S/--staged] [-W/--worktree] [-s/--source <提交>]
            [--ours | --theirs] [--merge] [-p/--patch]
```

- `-S/--staged`：恢复暂存区；`-W/--worktree`：恢复工作区。
- `-s/--source`：从指定提交/树对象恢复。
- 冲突解决：`--ours` / `--theirs` 取冲突一方（互斥），`--merge` 重新生成冲突标记。
- `-p/--patch`：交互式逐块选择；非交互环境避免。

## reset

重置 HEAD/暂存区/工作区到目标提交。

```bash
gxc reset [--soft | --mixed | --hard | --keep] [-q/--quiet]
          [--path <路径>]... [目标提交]
```

- `--soft` 只动提交，保留暂存区和工作区。
- `--mixed` 默认模式，动提交和暂存区。
- `--hard` 全部重置，危险，会丢工作区改动。
- `--keep` 保留工作区中不冲突的改动。
- `--path <路径>` 可以把指定路径移出暂存区；可重复。
- 目标默认 `HEAD`。

## stash

暂存与取回改动。

```bash
gxc stash push [-m/--message <说明>] [-u/--include-untracked | -a/--all] [-k/--keep-index]
gxc stash list [--grep <关键字>]
gxc stash pop [stash] [--index]
gxc stash apply [stash] [--index]
gxc stash drop [stash]
gxc stash show [stash] [-p/--patch | --stat]
gxc stash clear
```

不写子命令相当于 `stash push`。`stash` 参数默认 `stash@{0}`，也可写 `stash@{1}` 等。
- `-u` 包含未跟踪文件，`-a` 连忽略文件一起包含，`-k` 保留暂存区改动。
- `--index` 尽量同时恢复暂存区状态。

## rm

删除文件并记录到暂存区。

```bash
gxc rm <路径...> [--cached] [-f/--force] [-r/--recursive]
       [--ignore-unmatch] [-n/--dry-run]
```

- `--cached`：只从暂存区移除，保留工作区文件。
- `-f`：暂存区有改动时强制删除。
- `-r`：递归删除目录。
- `--ignore-unmatch`：路径不存在也不报错。
- `-n`：只演习。

## mv

移动/重命名文件并更新暂存区。

```bash
gxc mv <源> <目标> [-f/--force] [-n/--dry-run]
```

## revert

撤销某次提交，生成反向提交。

```bash
gxc revert <提交> [--no-edit] [-n/--no-commit] [-m/--mainline <父提交号>]
gxc revert --continue | --abort | --skip
```

- `--no-edit` 不打开编辑器。
- `-n/--no-commit` 只改工作区/暂存区不自动提交。
- 撤销合并提交用 `-m/--mainline` 指定主线父提交。
- 冲突时解决后 `--continue`，或 `--abort` / `--skip`。注意 `--no-commit` 不与冲突选项语义冲突，但通常单独使用。

## cherry-pick

把其他提交摘到当前分支。

```bash
gxc cherry-pick <提交...> [-n/--no-commit] [-e/--edit] [-s/--signoff]
                 [-m/--mainline <父提交号>]
gxc cherry-pick --continue | --abort | --skip
```

支持一次多个提交。冲突解决后使用 `--continue`，放弃用 `--abort`，跳过错过的当前提交用 `--skip`。

## ignore

管理 `.gitignore` 模板，内置模板和自定义模板都能用；追加时不会覆盖已有内容，会用 `# >>> gxc ignore: <名字>` / `# <<< gxc ignore: <名字>` 包起来喵~

```bash
gxc ignore [list]                  # 列出内置模板和我的模板
gxc ignore add <模板...> [-f/--force] [--file <路径>]
gxc ignore <模板...>               # 省略 add 也能直接追加
gxc ignore show [--file <路径>]
gxc ignore remove [模板...] [--file <路径>]
gxc ignore path                    # 模板目录 + 当前 .gitignore 路径
gxc ignore new <名字>              # 新建 ~/.config/gitx-tui/gitignores/<名字>
```

- 内置模板：`rust`、`node`、`python`、`go`、`java`、`macos`、`windows`、`linux`、`vscode`、`jetbrains`；别名如 `js`、`py`、`golang`、`mac`、`idea` 也能用。
- 自定义模板放在 `~/.config/gitx-tui/gitignores/<名字>`（也可以带 `.gitignore` 后缀），同名时优先用自定义模板。
- 默认写到当前仓库根目录的 `.gitignore`；`--file` 可以指定别的文件，支持 `~/`。
- 文件已存在时追加；同一个模板已经追加过会跳过，加 `-f/--force` 再追加一份。
- `gxc ignore remove` 只删 gxc 加的标记块，不动手写的内容；不写模板名时删掉所有 gxc 模板块。
- `gxc ignore show` 会带行号显示当前 `.gitignore`。
- 支持 `--json`。
