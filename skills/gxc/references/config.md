# gxc config 参考

`gxc config` 和 TUI 共用同一份配置文件：`~/.config/gitx-tui/config.toml`（如果设置了 `XDG_CONFIG_HOME` 则跟随它）。第一次运行时会自动写入带注释的默认配置，旧版平铺键会自动兼容并迁移到新区块喵~

## 命令

```bash
gxc config                  # 等同于 gxc config list
gxc config path             # 显示配置文件路径
gxc config show             # 原样显示配置文件内容
gxc config list             # 彩色列出所有配置项当前值
gxc config get <键>          # 读取配置项
gxc config set <键> <值>     # 修改并保存配置项
gxc config reset            # 恢复为默认配置文件
gxc config edit             # 用 $VISUAL / $EDITOR（默认 vi）打开配置文件
```

- 键名大小写不敏感，例如 `TUI.THEME` 等同于 `tui.theme`。
- `set` 的布尔值支持 `true/false`、`on/off`、`yes/no`、`1/0`。
- `set` 只修改指定键，其他配置项和 TUI 设置会保留。
- 旧版平铺键名（如 `proxy`、`theme`、`commit_limit`）仍然可以 `get/set`，会自动映射到新区块。
- 不确定环境哪里有问题时先跑 `gxc doctor`，会检查 git、gh 登录、配置格式和一个当前仓库喵~

## 配置区块与键

### `[network]`

| 键 | 默认值 | 说明 |
| --- | --- | --- |
| `network.proxy` | `https://v4.gh-proxy.org` | GitHub 加速镜像地址；`GXC_PROXY` 环境变量优先级更高 |

### `[cache.ttl]`

| 键 | 默认值 | 范围 | 说明 |
| --- | --- | --- | --- |
| `cache.ttl.repos_secs` | `300` | 60 - 86400 | 仓库列表缓存秒数 |
| `cache.ttl.detail_secs` | `900` | 60 - 86400 | 仓库详情与发行版缓存秒数 |
| `cache.ttl.search_secs` | `600` | 60 - 86400 | 搜索缓存秒数 |

### `[tui]`

| 键 | 默认值 | 说明 |
| --- | --- | --- |
| `tui.theme` | `mocha` | 内置 `latte/frappe/macchiato/mocha/violet`，或 `~/.config/gitx-tui/themes/<名字>.toml` |
| `tui.transparent` | `false` | TUI 透明背景 |
| `tui.default_page` | `home` | 启动页：`home/repositories/starred/search/trending/account/notifications/gists/local/insights` |
| `tui.show_file_tree` | `false` | 仓库页文件树预览 |
| `tui.show_readme` | `false` | 仓库页 README 预览 |
| `tui.language_icons` | `true` | 语言使用 Nerd Font 图标 |
| `tui.commit_limit` | `50`（10 - 100） | 提交页每页条数 |

### `[search]`

| 键 | 默认值 | 说明 |
| --- | --- | --- |
| `search.include_forks` | `false` | 搜索是否包含 Fork |
| `search.history` | `[]` | 最近搜索，最多 8 条 |

### `[release.defaults]`

| 键 | 默认值 | 说明 |
| --- | --- | --- |
| `release.defaults.draft` | `false` | 新发行版默认草稿 |
| `release.defaults.prerelease` | `false` | 新发行版默认预发布 |
| `release.defaults.generate_notes` | `true` | 默认自动生成说明 |
| `release.defaults.latest` | `false` | 默认标记最新 |

### `[paths]`

| 键 | 默认值 | 说明 |
| --- | --- | --- |
| `paths.download_dir` | `~/Downloads/gitx-tui` | TUI 下载目录 |
| `paths.clone_dir` | `~/gitx-tui/clones` | TUI clone 目录 |
| `paths.local_clone_dir` | `~/gitx-tui/local` | 本地克隆管理目录 |

### `[state]`

| 键 | 默认值 | 说明 |
| --- | --- | --- |
| `state.pinned_repos` | `[]` | 置顶仓库，最多 24 个 |
| `state.recent_repos` | `[]` | 最近访问仓库，最多 8 个 |
| `state.download_history` | `[]` | 下载记录，程序自动维护，`set` 会拒绝手动修改 |

列表可以用逗号分隔设置，例如：

```bash
gxc config set state.pinned_repos "owner/a,owner/b"
gxc config set search.history "git,rust"
```

### `[cli]` 与 `[cli.download]`

| 键 | 默认值 | 说明 |
| --- | --- | --- |
| `cli.download_dir` | `""` | gxc 默认下载目录，空表示当前目录；支持 `~/` |
| `cli.clone_dir` | `""` | gxc clone 默认父目录，空表示当前目录；支持 `~/` |
| `cli.no_proxy` | `false` | 默认直连 GitHub，等同于每次给 gxc 加 `--no-proxy` |
| `cli.download.release_limit` | `30`（1 - 100） | `gxc download --release` 列表数量 |
| `cli.download.resume` | `true` | 是否断点续传；`false` 时忽略旧 `.part` 重新下载 |

`--no-proxy` 命令行选项仍然可以覆盖 `network.proxy`（始终直连）；`GXC_PROXY` 环境变量优先于配置文件里的 `network.proxy`。

## 旧版平铺键兼容

旧配置里的顶层键会自动迁移到对应区块：

- `proxy` -> `network.proxy`
- `theme` / `transparent` / `default_page` / `show_file_tree` / `show_readme` / `language_icons` / `commit_limit` -> `tui.*`
- `repos_ttl_secs` / `detail_ttl_secs` / `search_ttl_secs` -> `cache.ttl.*`
- `search_forks` -> `search.include_forks`；`search_history` -> `search.history`
- `release_default_*` -> `release.defaults.*`
- `download_dir` / `clone_dir` / `local_clone_dir` -> `paths.*`（注意旧键 `download_dir` 映射到 TUI 路径，不是 `cli.download_dir`）
- `pinned_repos` / `recent_repos` / `download_history` -> `state.*`

## 示例

```bash
gxc config set cli.download_dir ~/Downloads/gxc
gxc config set cli.clone_dir ~/code
gxc config set cli.download.release_limit 20
gxc config set cli.download.resume off
gxc config set cli.no_proxy on
gxc config set network.proxy https://v4.gh-proxy.org
gxc config set tui.theme violet
gxc config set cache.ttl.repos_secs 600
gxc config get cli.download.resume
gxc config list
gxc config reset
```
