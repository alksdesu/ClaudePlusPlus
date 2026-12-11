# Windows Desktop 18.35363 / CLI 2.1.335

验证日期：2026-12-04 至 2026-12-05（18.35363.0.0 结构适配）、2026-12-11（18.35363.2.0 只读回归）。适配版本：Claude++ 0.5.14。

## 修改范围

- 发现 `Claude-Data/claude_<publisher>` 下的新 profile，保留旧数据目录并按实际路径去重。
- Fast Mode、提示词屏蔽从这些 profile 查找内置 CLI；Fast wrapper 还原覆盖新旧目录。
- 独立的内置 CLI / wrapper 子进程仍算 Desktop 活动，避免主界面退出后误写数据。
- 更新守护在后续唤醒时接入新增 profile 的会话池与 CLI 目录。
- 识别新版独立预热函数、缩短的模块导出和新增的 `code_mode` 检查。只修改第三方部署判断，保留组织 launcher、Code 策略与其他拒绝条件。
- 提示词目标文本在 2.1.335 中未漂移，无须更换或放宽匹配规则。
- Desktop 升到 18.35363.2.0 后 ASAR 结构未变：对实际安装包只读回读（配置、预热、Fast、语言、Computer Use 全部入口及 exe 完整性、官方原版校验）全部通过，识别规则无需改动。

## Windows MSVC 构建

已使用 Rust 1.100.1、Visual Studio Build Tools 2026（MSVC 14.52）、Windows SDK 10.0.26100 验证 `x86_64-pc-windows-msvc` release 构建和 NSIS 安装包。所需 C++ 组件可从仓库根目录的 `.vsconfig` 导入微软安装器。

MSVC 回归结果：204 项 Rust 测试通过、7 项专用样本测试按标记忽略；31 项前端测试和 TypeScript 检查通过。进程扫描测试实际枚举临时 `claude.exe` / `claude-real.exe` 子进程；只读状态测试验证不创建或改写设置文件，同时保留 UI 状态查询的自动认领行为。

在仓库根目录执行：

```powershell
npm ci
npm run check
npm run test:ui
npm run vite:build
cargo test --release --locked --target x86_64-pc-windows-msvc --manifest-path src-tauri/Cargo.toml --features tauri/custom-protocol
npm run build -- --target x86_64-pc-windows-msvc --bundles nsis -- --locked
```

安装包位于 `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/`；同一 release 目录的 `claude-plus-plus.exe` 已内嵌前端，可单独打包为免安装版，运行仍需要 WebView2 Runtime。

## 只读检查

在 `src-tauri` 下运行：

```powershell
cargo run --example compatibility_status
```

报告包含会话数量、数据目录标签、Desktop / CLI 版本、Fast Mode、原生功能与提示词屏蔽状态，不打印聊天内容或账号标识。不进行注册、归一或补丁安装。

## 提示词真实副本测试

```powershell
$env:CLAUDEPP_TEST_CLI = '原版 claude.exe 的绝对路径'
cargo test --lib real_cli_prompt_roundtrip -- --ignored --nocapture
```

测试读取原版文件，只修改和执行临时副本；验证 9 个段、35 处覆写、修改前后 `--version`、journal 还原后的逐字节一致性，并确认源文件未改动。它不发起模型请求，也不证明服务端行为或已有会话的提示词快照已改变。

## Desktop 整包副本测试

先复制官方应用目录到普通用户可写目录，再运行已有的 `computer_use_probe`：

```powershell
cargo run --example computer_use_probe -- status COPY_APP STORE
cargo run --example computer_use_probe -- apply COPY_APP STORE '' '{"computerUse":true,"chinese":true,"simulators":true,"prewarm":true,"fastModeStatus":true}'
cargo run --example computer_use_probe -- status COPY_APP STORE
cargo run --example computer_use_probe -- restore COPY_APP STORE
```

`COPY_APP` 和 `STORE` 必须分离。探针拒绝操作正式安装目录。核对还原前后 `claude.exe`、`resources/app.asar`、`resources/ion-dist.asar` 的 SHA-256；还可切换到仅中文的组合，验证从备份重新生成补丁。

本次另对主进程 16 种功能组合执行规则回读，并检查整包补丁中 7 个改写脚本的 JavaScript 语法。会话注册、归一、Codex 导入与清理通过临时数据回归测试；真实账号数据只读扫描。没有通过真实 API 请求验证 Fast 计费/速度，也没有操控真机或 Android 模拟器验证工具调用。
