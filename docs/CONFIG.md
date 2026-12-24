# 配置、网络与缓存

## 配置文件

默认路径：

```text
~/.config/gitx-tui/config.toml
```

`gxt settings` 会写入这个文件；也可以手动编辑，重启后生效。

```toml
theme = "mocha"
transparent = false
proxy = "https://v4.gh-proxy.org"
repos_ttl_secs = 300
detail_ttl_secs = 900
search_ttl_secs = 600
search_history = []
search_forks = false
show_file_tree = false
show_readme = false
language_icons = true
download_dir = "~/Downloads/gitx-tui"
clone_dir = "~/gitx-tui/clones"
local_clone_dir = "~/gitx-tui/local"
pinned_repos = []
recent_repos = []
default_page = "home"
```

| 字段 | 说明 |
| --- | --- |
| `theme` | `latte`、`frappe`、`macchiato`、`mocha`、`violet`，或 `~/.config/gitx-tui/themes/` 里的自定义主题名 |
| `transparent` | 默认关闭；开启后页面、标题栏、页脚、卡片、按钮和弹窗背景透明，终端壁纸会透出来；彩色标签和强调色保持不透明 |
| `proxy` | 公开 API 与发行版下载的加速地址 |
| `repos_ttl_secs` | 仓库和收藏列表缓存时间 |
| `detail_ttl_secs` | 仓库详情、文件树、README、发行版、Actions、议题和通知缓存时间 |
| `search_ttl_secs` | 搜索结果和热门列表缓存时间 |
| `commit_limit` | 提交页每页读取的提交条数（滑到底部会自动按这个条数加载下一页），10–100，默认 50 |
| `search_history` | 最近搜索，最多 8 条 |
| `search_forks` | 仓库搜索要不要把 Fork 也算进去，默认关闭，可在设置页「界面」里切换 |
| `show_file_tree` | 是否加载仓库文件树 |
| `show_readme` | 是否加载 README |
| `language_icons` | 语言名称是否用 Nerd Font 图标显示；没有对应图标的语言会自动退回文字，默认开启 |
| `download_dir` | 下载目录，支持 `~/` 开头 |
| `clone_dir` | 普通 `git clone` 的目录，支持 `~/` 开头 |
| `local_clone_dir` | 本地克隆管理页的专用目录，和普通克隆分开；在本地页按 `e` 修改 |
| `pinned_repos` | 首页置顶仓库，`owner/name` 数组，最多 24 个 |
| `recent_repos` | 首页最近访问的仓库，`owner/name` 数组，最多 8 个，打开仓库时自动记录 |
| `default_page` | 启动页：`home`、`repositories`、`starred`、`search`、`trending`、`account`、`notifications`、`gists`、`local`、`insights`，默认 `home` |

## 收藏夹文件

收藏夹分类现在单独存放在 `~/.config/gitx-tui/star_folders.toml`，不再写进 `config.toml`。可以整份复制到另一台设备，或者直接分享给朋友：

```toml
version = 1

[[folders]]
name = "工具"
repos = [
  "owner/repo",
  "another-owner/another-repo",
]
```

- 一个仓库可以同时属于多个收藏夹，最多 32 个收藏夹。
- `repos` 里的 `owner/name` 不要求已经点过星星：取消收藏、从别处迁移过来的项目也会继续显示在收藏夹里。
- 收藏夹页可以用 `a` 手动加仓库（支持 `owner/name`、GitHub 地址和 `.git` 结尾），`y` 复制当前收藏夹的仓库清单，`Y` 复制文件路径，`o` 用系统默认程序打开文件，`r` 从磁盘重新读取。
- 旧版本写在 `config.toml` 里的 `[[star_folders]]` 会在第一次启动时自动迁移到新文件。

## 主题

主题文件位于 `themes/`：

```text
themes/latte.toml
themes/frappe.toml
themes/macchiato.toml
themes/mocha.toml
```

优先读取 `~/.config/gitx-tui/themes/`，其次读取当前目录的 `themes/`，最后使用编译进二进制的同一套主题。

自定义主题：

1. 新建 `~/.config/gitx-tui/themes/neon.toml`，名字只用字母、数字、`-` 和 `_`。
2. 写入与内置主题相同的颜色键，至少包含 `base`、`mantle`、`crust`、`surface0`、`surface1`、`surface2`、`overlay0`、`overlay1`、`overlay2`、`text`、`subtext0`、`subtext1`、`blue`、`green`、`peach`、`red`，共 16 个以上。
3. 在 `config.toml` 里写 `theme = "neon"`，或运行 `gxt settings` 在主题卡片里点选。

主题文件里的 `name` 是设置页显示的标题，例如 `name = "Neon"`。所有内置和自定义主题都会出现在设置页，按 `t` 也会在全部主题之间循环。

## 网络

公开 API（仓库详情、文件树、README、发行版、搜索）先走代理：

```text
https://v4.gh-proxy.org/https://api.github.com/...
```

发行版资产和源码包下载先走：

```text
https://v4.gh-proxy.org/https://github.com/...
```

以下请求直接访问 GitHub：

- `/user`、`/user/repos`、`/user/starred`、`/rate_limit`、`/notifications`
- 私有仓库详情、私有仓库 Actions 与私有仓库议题
- 手动触发工作流
- 通知已读操作
- Star 操作
- 仓库编辑

这样登录凭据不会发给第三方代理，公共代理也不会承载私有仓库数据。公开代理失败时会回退到直连；发行版下载失败也会尝试直连。

## 缓存

缓存目录：

```text
~/.cache/gitx-tui
```

数据按更新时间保存为 JSON。`gxt cache` 可以查看统计，`gxt cache clear` 或 `gxt settings` 里的缓存管理可以清理；`gxt cache prune` 只删 7 天前的旧缓存，TUI 缓存管理（`c` 打开的全屏页）里选中分组后按 `p` 清本组旧缓存、按 `P` 清全部旧缓存，还能翻看每个分组里的文件名、大小和更新时间。缓存键包括：

- `repos_*`、`starred_*`
- `search_*`
- `repo_*`、`releases_*`、`tree_*`、`readme_*`
- `actions_*`、`actions_jobs_*`、`actions_workflows_*`
- `issues_*`、`notifications_*`
- `user`、`rate_limit`