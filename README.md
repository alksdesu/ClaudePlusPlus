# Claude++

**简体中文** · [English](README.en.md)

让同一台机器上的 Claude Desktop 和 Claude Code CLI 共用会话，导入 Codex 对话，并为 API key 登录的 Desktop 打开 Fast Mode、Computer Use 等原生功能。

![Tauri](https://img.shields.io/badge/built%20with-Tauri-blue) ![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS-informational) ![License](https://img.shields.io/badge/license-AGPL--3.0-green)

## 为什么需要

Desktop 按账号和组织分开存放 Code 会话的元数据。换个渠道或账号登录，之前的会话就从列表里消失；CLI 会话没有这份元数据，在 Desktop 里根本看不到。会话转录其实一直是两边共用的（`~/.claude/projects/`），被隔开的只是元数据。

## 功能

| 功能 | 说明 |
|---|---|
| 存储归一 | Windows 和 macOS 的 Code 会话按账号和组织独立保存，可修复旧版目录链接。Cowork 仍可归一和备份 |
| 会话互认 | CLI 会话注册到 Desktop 里接着聊；从 Desktop 注销后，CLI 照样能 `claude -r`。转录不复制 |
| 分支归组 | rewind、resume 和 compact 续聊折叠成一组，默认只显示、注册最新的一条。fork 独立成组，后续压缩仍归到该分叉 |
| Codex 导入 | 把 Codex 独有的对话转成 Claude 转录，重复导入不会多出副本，Codex 的会话本身不动 |
| 会话预览 | 单击会话打开只读预览，大会话只加载最后 300 条 |
| 删除与清理 | 两边一起删除会话，或清理 Desktop 留下的删除标记。删掉的转录进系统回收站 |
| Fast Mode | 在模型菜单中切换 Fast。实际可用性取决于模型、账号和服务端 |
| 提示词屏蔽 | 抹掉 Claude Code 注入的限制类提示词段，行为引导不动；支持 Windows 和 macOS 的 Desktop 自带、原生安装与 npm CLI，随时还原 |
| 原生功能 | 打开 Desktop 自带、但对 API key 模式关着的功能，见下节 |
| 托盘守护 | 自动归一支持共享的会话池，跳过 Windows 和 macOS 的 Code 目录。Desktop 或 CLI 更新后自动补上 Fast Mode |

## 原生功能

| 功能 | Windows | macOS |
|---|:-:|:-:|
| Computer Use | ✓ | ✓（含后台模式） |
| 简体与繁体中文 | ✓ | ✓ |
| Fast Mode 原生开关 | ✓ | ✓ |
| CLI 原生预热（实验） | ✓ | ✓ |
| 模拟器 | Android | iOS / Android |

- 在「功能增强」页勾选并应用，在「备份与恢复」页还原。功能可以任意组合，每次都从官方备份重新生成。
- 装完要去 Desktop 设置里自己打开对应开关、完成授权。
- Windows 和 macOS 上若预热显示「Desktop 内置」，由 Desktop 根据凭据、CLI 版本和工作区条件决定是否预热，Claude++ 不会重复安装。
- Windows：应用和还原都要管理员确认；改过的 exe 不再带官方签名，还原后恢复；Desktop 更新后要回来重新应用。Android 模拟器需要本机装好 Android SDK 和模拟器。
- macOS：需要钥匙串里有效的代码签名身份，不支持 ad-hoc。重签会改变应用身份，可能要重新登录、重新授权。开启「自动维护 Desktop 更新」后，更新装完会自动把功能装回去，新版还没适配的先保持官方原样。
- macOS 会按代码结构识别新版入口，支持目录和 ASAR 两种资源布局；结构或完整性校验不通过时停止安装，保留官方版本。
- Desktop 被外部改过，或者新版的结构认不出来，都会拒绝修改，不会去猜。

## 上手

1. 从 [Releases](https://github.com/alksdesu/ClaudePlusPlus/releases/latest) 下载。Windows 用安装包或免安装 exe；macOS（Apple 芯片）打开 `Claude++.app`，应用没有签名，第一次要右键 → 打开。
2. 确认会话已保存后，完全退出 Claude Desktop。若正在提示无法保存，请先保留窗口并备份未保存的内容。
3. 在「存储归一」页检查目录。若显示「待修复」，点击「修复保存目录」。其他支持共享的会话池可按需归一。
4. 「Claude 会话」页勾选 CLI 会话并注册，在 Desktop 里打开对应项目就能接着聊。
5. 「Codex 导入」页一键迁移（先退出 Codex），再回「Claude 会话」页注册。
6. 「Fast Mode」页点安装，页面底部能看到最近的回复有没有真的走 fast。
7. 「功能增强」页勾选要装的原生功能，点「应用更改」。

### 原生 Fast Mode

升级前保存会话并完全退出 Desktop，在「Fast Mode」页点「升级 Fast 补丁」。macOS 选择有效的签名身份，Windows 按需确认管理员提示。首次使用点「安装 Fast 补丁」。也可以在「功能增强」页保留原有勾选，点「应用更改」。两个入口管理同一个原生开关，单独还原 Fast 会保留其他功能。

在支持原生 Fast 的 macOS 和 Windows Desktop 上，补丁默认移除本机第三方 Code 会话启动时 Desktop 添加的 `CLAUDE_CODE_DISABLE_FAST_MODE=1`。启动参数未指定 Fast 时，沿用 Desktop 已保存的偏好，并同步到 SDK。明确关闭 Fast 的选择优先，组织策略、受管启动器和远程会话的设置仍然生效。

Claude++ 按[官方网关说明](https://code.claude.com/docs/en/fast-mode#use-fast-mode-behind-proxies-and-llm-gateways)处理本机第三方网关的 Fast 可用性预检。仅使用 Token 的网关设置 `CLAUDE_CODE_SKIP_FAST_MODE_ORG_CHECK=1`，使用 API key 的网关设置 `CLAUDE_CODE_SKIP_FAST_MODE_NETWORK_ERRORS=1`。这些变量只作用于会话进程，不复制凭证，也不改全局环境。若 API 因组织禁用 Fast 而拒绝请求，CLI 会关闭 Fast 并以标准速度重试。

支持原生 Fast 的版本直接运行内置 CLI，旧版仍使用启动器。macOS 会在原生会话设置中保留手动关闭的选择，重新开启后跟随 Desktop 偏好。升级时会核对旧启动器和提示词记录；macOS 会检查两份配置目录中的旧版本与已发布槽位，统一迁移。无法确认来源的副本会保留并提示核对。重启 Desktop 后，在模型菜单里选择 Fast。查看「Fast Mode」页的回复统计，或查看单条回复的 `usage.speed`，其中 `fast` 表示加速，`standard` 表示标准速度。统计按回复去重，包含 Fable 5.2。

## Desktop 提示无法保存会话

若 Desktop 提示 `Couldn’t save this session`，请先保留窗口并备份未保存的内容。Windows 可检查当前配置的 `logs/main.log`，macOS 可检查 `~/Library/Logs/Claude/main.log` 或 `~/Library/Logs/Claude-3p/main.log`。如果日志里的 `PlantDetectedError` 或 `ENOTDIR` 指向 `claude-code-sessions` 下的目录链接，退出 Desktop 后在「存储归一」中点击「修复保存目录」。

「修复保存目录」只处理目标是已发现的 Code 普通目录且有同名 `.bak-<时间戳>` 备份的旧链接。修复会复制并校验链接目标的当前内容，再换成普通目录，保留原目标和旧备份。请勿再运行会重建链接的旧版 Claude++。

不同配置的 Code 列表不再自动同步。Claude++ 根据日志和目录修改时间选择操作目录，macOS 还会核对当前账号和组织，请在「Claude 会话」核对账号和组织。如果仍有会话缺失，可在该页注册已有 CLI 转录，也可通过 Desktop 的 `Help > Troubleshooting > Import Claude Code CLI Sessions` 导入。没有落盘的内容无法靠目录修复恢复。

## 安全

- Desktop 或 Codex 开着时拒绝写入。
- 归一和迁移不改会话转录；归一前原目录保留为 `.bak-<时间戳>`；删除一律进回收站。
- 改 Desktop 前先完整备份，在副本上改完并校验才替换，中途失败可以还原。
- Fast 可能产生额外费用。服务端决定权限、计费和实际响应速度。

## 构建

需要 Node.js 20 或更高版本和 Rust stable。Windows 默认 MSVC 工具链还需要 Visual Studio Build Tools 的「使用 C++ 的桌面开发」及 Windows SDK。可在微软安装器中导入仓库根目录的 [`.vsconfig`](.vsconfig)，选中本项目需要的 MSVC x64/x86 和 Windows 11 SDK 组件；只安装 Visual Studio Installer 本身还不能编译。

```bash
npm install
npx tauri build
```

出包要用 `npx tauri build`，直接 `cargo build` 出的 exe 会去连开发服务器，打开是空白页。测试用 `npm run check`、`npm run test:ui` 和 `cd src-tauri && cargo test`。

## Windows 18.x 适配

0.5.14 支持新版 `%LOCALAPPDATA%\Claude-Data\claude_<包发布者>\` 数据目录，同时保留旧版 `Claude-3p` / `Claude` 的发现与还原。会话扫描、存储归一、Fast wrapper、提示词屏蔽共用目录发现；守护线程也会接入运行后新出现的目录。

已在 Windows Desktop `19.56994.1.0` 和内置 CLI `2.1.355` 的副本上验证原生功能组合、Fast 开关、内置预热识别和提示词还原。更新后遇到资源为空、注册状态异常或 Cowork 服务指向其他版本时，先完成系统更新再重新检测。详见 [Windows 兼容性验证](docs/windows-compatibility.md)。

## 免责

非官方工具，依赖 Claude Desktop 的内部结构，Desktop 更新后部分功能可能要等适配。

## License

AGPL-3.0-only
