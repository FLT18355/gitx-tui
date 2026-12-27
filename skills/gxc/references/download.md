# gxc download 参考

带加速和断点续传的文件/仓库源码/Release 资产下载命令。

```bash
gxc download <来源> [-o/--output <文件或目录>] [-b/--branch <分支>]
             [-f/--force] [--restart] [--release]
             [--tag <Release标签>] [--asset <资产文件名>]
```

全局 `--no-proxy` 可关闭 GitHub 加速。

## 三种来源

### 1. 普通 http(s) 链接

```bash
gxc download https://example.com/file.zip
gxc download https://example.com/file.zip -o /tmp/file.zip
gxc download https://example.com/file.zip -o /tmp/downloads/
```

- 默认文件名取 URL 路径最后一段（去掉查询参数和 `#`）。
- 只有 `https://github.com/` 开头的 URL 会尝试加速；普通域名直连。
- 仍支持 `.part` 断点续传和大小校验。

### 2. GitHub 仓库源码 zip

```bash
gxc download owner/repo
gxc download owner/repo -b dev
gxc download owner/repo -o /tmp/src/ --force
```

- 写 `owner/repo` 会下载源码 zip；不写 `-b` 时依次尝试 `main`、`master`。
- `-b/--branch <分支>` 指定分支，只尝试该分支。
- 生成文件名形如 `<repo>-<branch>.zip`。
- 注意：源码包模式要把仓库写成 `owner/repo`；直接给 `https://github.com/owner/repo` 会被当作普通 URL 处理，不会自动变成源码 zip。

### 3. Release 资产

```bash
# 交互选择（需要真实终端）
gxc download owner/repo --release
gxc download owner/repo --release -o ~/Downloads --force

# 非交互/脚本指定版本和资产
gxc download owner/repo --release --tag v1.0.0 --asset file-linux.tar.gz -o /tmp/
```

- `--release` 与 `--branch` 互斥。
- 来源可以是 `owner/repo` 或 GitHub 仓库链接 `https://github.com/owner/repo`。
- 不带 `--tag` 时列出最近 30 个 Release（数量由 `[cli.download] release_limit` 控制），用 `↑/↓` 或 `j/k` 移动，Enter 确认，Esc/q 取消；需要 stdin/stdout 都是终端。
- 选完 Release 后列出资产，用同样方式选择；只有一个资产会自动选中。
- `--tag <标签>` 跳过 Release 菜单直接指定版本。
- `--asset <文件名>` 跳过资产菜单，必须和实际资产名完全一致（可先用 `gh release view <标签> --repo owner/repo --json assets --jq '.assets[].name'` 查看资产名，或在交互式终端不传 `--asset` 查看列表）。
- 没有 TTY（CI、管道、自动化）时，请显式传 `--tag` 和 `--asset`，不要依赖交互选择。
- Release 查询依赖本机 `gh` 已登录；下载本身使用 HTTP，不走 `gh` 下载。

## 输出路径规则

- `-o` 不写：如果配置了 `[cli] download_dir` 就保存到该目录，否则保存到当前目录，用默认文件名。
- `-o` 是已存在目录或以 `/` 结尾：视为目录，自动拼接原文件名，目录不存在会创建。
- `-o` 其他情况：视为完整目标文件路径，父目录会自动创建。
- `-o` 支持 `~/` 展开。
- 目标文件已存在且没加 `--force` 会报错拒绝覆盖；加 `-f/--force` 才覆盖。

## 断点续传与重试

- 下载过程写入 `<目标>.part`，断线后保留临时文件，下次从已写入字节用 HTTP Range 继续；若 `[cli.download] resume = false` 则每次忽略旧 `.part` 重新下载。
- 加速镜像失败切直连时也会接着已有 `.part` 进度续传，不会从 0 重下。
- 大小不匹配/错误页会被识别并重试或报错，不会把坏文件当成功。
- `--restart`：忽略并删除旧 `.part`，从头下载。
- `--force`：允许最终目标文件被覆盖。
- 进度条只在交互终端显示；非交互环境也能正常下载并输出结果摘要。

## 常见示例

```bash
# 下载并续传半截文件
gxc download FLT18355/gitx-tui --release --tag v1.5.1 \
  --asset gxt-1.5.1-x86_64-unknown-linux-gnu.tar.gz -o /tmp/

# 覆盖已有文件并重新开始
gxc download https://example.com/big.iso -o /tmp/big.iso --force --restart

# 直连不加速
gxc download owner/repo --no-proxy -o /tmp/
```
