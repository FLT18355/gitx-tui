# CLI 用法

`gxt` 是 gitx-tui 编译出的二进制名。完整参数以 `gxt -h` 为准，本文给出常用组合。

## 命令总览

| 命令 | 作用 |
| --- | --- |
| `gxt` | 打开 GitHub 工作台 |
| `gxt <owner/repo>` | 直接打开这个仓库（也接受 GitHub 链接） |
| `gxt open <owner/repo>` | 同上，显式写法 |
| `gxt search [关键词]` | 打开搜索页；带关键词就直接搜索 |
| `gxt clone <owner/repo> [目录]` | 走加速镜像克隆仓库，默认克隆到当前目录 |
| `gxt info <owner/repo>` | 仓库概览：简介、星标、语言、分支、许可 |
| `gxt releases <owner/repo> [-n <条数>]` | 列出发行版 |
| `gxt issues <owner/repo> [-n <条数>]` | 列出打开的议题 |
| `gxt pulls <owner/repo> [-n <条数>]` | 列出打开的合并请求 |
| `gxt readme <owner/repo>` | 直接打印 README |
| `gxt settings` | 打开全局设置 TUI |
| `gxt status [路径]` | 打印本地仓库状态 |
| `gxt log [路径] [-n <条数>]` | 打印最近提交 |
| `gxt tags [路径]` | 打印标签 |
| `gxt add <路径...>` | 暂存本地改动 |
| `gxt commit -m <信息> [-a] [--amend]` | 提交本地改动 |
| `gxt pull [路径] [--rebase]` | 拉取远端改动 |
| `gxt fetch [路径] [--prune]` | 更新远端引用 |
| `gxt tag new <标签> [-m <说明>]` | 创建本地标签 |
| `gxt tag delete <标签>` | 删除本地标签 |
| `gxt tag push [标签]` | 推送标签到 origin |
| `gxt push [路径]` | 推送当前分支 |
| `gxt config [show\|path\|get <键>\|set <键> <值>]` | 查看或修改配置 |
| `gxt commits <owner/repo> [-n <条数>]` | 打印远端仓库提交 |
| `gxt branches <owner/repo>` | 打印远端仓库分支 |
| `gxt switch <分支> [路径]` | 切换本地分支 |
| `gxt cache [stats\|path\|clear\|prune]` | 查看、清理或清掉 7 天前的旧缓存 |
| `gxt doctor` | 检查 git、GitHub 登录、配置和缓存 |

路径参数省略时使用当前目录。

## 选项

| 选项 | 说明 |
| --- | --- |
| `--theme <latte\|frappe\|macchiato\|mocha\|violet>` | 指定主题 |
| `-n`, `--limit <条数>` | `log` 显示条数，默认 20 |
| `-h`, `--help` | 显示帮助；`gxt <命令> -h` 看子命令详情 |
| `-V`, `--version` | 显示版本 |

## 子命令帮助

```bash
gxt help             # 全部命令
gxt help clone       # 某个命令的用法、说明和示例
gxt clone -h         # 等价写法
gxt --help releases
```

帮助主题：`open` / `search` / `clone` / `info` / `releases` / `issues` / `pulls` / `readme` / `status` / `log` / `add` / `commit` / `pull` / `fetch` / `tags` / `tag` / `push` / `switch` / `commits` / `branches` / `config` / `cache` / `doctor` / `settings`。

## 示例

```bash
gxt
gxt ratatui/ratatui
gxt open https://github.com/ratatui/ratatui
gxt search ratatui
gxt clone ratatui/ratatui
gxt clone ratatui/ratatui ~/code/ratatui
gxt info ratatui/ratatui
gxt releases ratatui/ratatui -n 5
gxt issues ratatui/ratatui
gxt pulls ratatui/ratatui
gxt readme ratatui/ratatui
gxt settings
gxt status .
gxt log . -n 50
gxt add .
gxt commit -m "feat: 新功能" -a
gxt pull --rebase
gxt fetch --prune
gxt tags .
gxt tag new v1.2.0 -m "发布 1.2.0"
gxt tag push v1.2.0
gxt push .
gxt config show
gxt config get commit_limit
gxt config set commit_limit 80
gxt commits ratatui/ratatui -n 10
gxt branches ratatui/ratatui
gxt switch main .
gxt cache clear
gxt cache prune
gxt doctor
```

`gxt clone` 默认把仓库克隆到当前目录，也可以给第二个参数指定目录。初始克隆地址来自配置里的 `proxy`，走加速镜像；完成后 `origin` 会指回干净的 GitHub 地址，后续拉取和推送按本机的 git 配置来喵~

`gxt info`、`gxt releases`、`gxt issues`、`gxt pulls`、`gxt readme` 都是只读接口，复用同一套 `proxy` 加速配置喵~

## 退出码

| 退出码 | 含义 |
| --- | --- |
| `0` | 正常结束 |
| `1` | 运行命令失败，例如不是 git 仓库或 git 操作失败 |
| `2` | 参数错误 |

TUI 键位见 [KEYBINDINGS.md](KEYBINDINGS.md)。