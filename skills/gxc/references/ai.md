# 给 AI 和脚本用的 gxc

`gxc` 现在有一层机器可读模式，适合 AI Agent、CI 和脚本调用喵~

## 三个全局开关

```bash
gxc --json status
gxc --no-input push
gxc --no-color branch
```

| 开关 | 环境变量 | 作用 |
| --- | --- | --- |
| `--json` | `GXC_JSON=1` | 输出 `{"ok":true,"data":...}` 信封，stdout 只留 JSON |
| `--no-input` | `GXC_NO_INPUT=1` | 禁止 git / gh 交互提问，stdin 不喂给交互命令 |
| `--no-color` | `GXC_NO_COLOR=1` 或 `NO_COLOR=1` | 强制纯文本，不输出 ANSI 颜色 |

`--json`、`--no-input`、`--no-color` 都是全局选项，可以放在子命令前，也可以放在子命令后面喵~

## JSON 输出格式

成功时 stdout：

```json
{"ok":true,"data":{"...": "..."}}
```

失败时 stderr：

```json
{"ok":false,"error":"错误说明"}
```

失败时退出码仍然是非零，AI 可以同时看 `ok` 和退出码喵~

## 已支持 JSON 的命令

- `clone`
- `status`
- `log`
- `branch`（列表、创建、删除、重命名）
- `tag`（本地 / 远端列表、创建、删除）
- `remote`（列表、添加、删除、修改地址）
- `diff`
- `show`
- `undo`
- `discard`
- `squash`
- `ignore`（list / add / show / remove / path / new）
- `doctor`
- `about`
- `config`（path / show / list / get / set / reset）
- `workflow`
- `runs`
- `pr`
- `issue`
- `release`
- `download`（普通下载和 Release 下载）
- `help`（命令清单和单个命令的参数清单）

例如：

```bash
gxc --json status
gxc --json log -n 5
gxc --json branch
gxc --json tag -n 10
gxc --json undo
gxc --json undo -n 2
gxc --json discard --keep -n 2
gxc --json squash -n 3 -m "feat: 合并提交"
gxc --json ignore add rust node
gxc --json ignore list
gxc --json download owner/repo --release --list
gxc --json download owner/repo --release --latest --asset app.tar.gz
gxc --json about
gxc --json release -n 5
gxc --json help
gxc --json help tag
gxc --json config get network.proxy
gxc --json doctor
```

`gxc --json help` 会返回所有命令的 `name`、`about`、`aliases`、`usage`，`gxc --json help <命令>` 还会返回参数列表，方便 AI 自己发现能力喵~

## 非交互下载 Release

`--no-input` 或 `--json` 下不能上下选择 Release 文件，必须显式指定：

```bash
gxc --json download owner/repo --release --tag v1.2.0 --asset app-linux.tar.gz -o ~/Downloads
```

Release 只有一个可下载文件时可以省略 `--asset`；有多个文件时 `--json` 会直接报错，提示补上 `--asset` 喵~

## 推荐给 AI 的流程

```bash
gxc --json doctor          # 先确认环境
gxc --json clone owner/repo -o code
cd code
gxc --json status
gxc --json diff --name-status
gxc --json branch
gxc --json log -n 5
gxc --json tag -n 5
```

写操作先看帮助：

```bash
gxc --json help commit
gxc --json help push
```

然后按普通方式执行；写操作目前以退出码为准，stdout 的人类提示不影响 AI 判断成功与否喵~

`undo --hard`、`discard` 这类会丢改动的写操作在 `--no-input` / `--json` 下必须显式加 `--force`，否则会报错而不是卡在确认提示喵~
`--json about` 会返回项目名、版本、仓库、`works_with: ["pi"]` 和功能清单，适合让 AI 自报家门喵~

直接写 `gxc owner/repo` 等价于 `gxc clone owner/repo`，同样支持 `--json` 和 `--no-proxy`喵~
