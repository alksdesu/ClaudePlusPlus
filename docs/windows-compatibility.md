# Windows Desktop 19.56994.1.0 / CLI 2.1.355

Claude++ 0.5.21 在官方包副本上验证了 Computer Use、中文、Android 模拟器和 Fast Mode 的组合安装与逐字节还原。预热显示「Desktop 内置」，由 Desktop 自行检查凭据、CLI 版本、工作区和组织策略。旧版 19.9903.1 和 18.35363.2 仍可使用原来的五项组合。

## 更新后无法启动

Windows 有时会延迟注册已下载的新包。即使应用状态显示正常，旧程序也可能仍被系统启动。先保存工作，退出 Desktop，完成官方更新后再重新检测。若 Cowork 服务仍占用旧版，可以在保存其他工作后重启 Windows。保留会话目录和原始备份。

管理器交叉检查注册信息、程序版本、资源文件和正在运行的 Cowork 服务路径。同版后台服务可以继续运行。若发现部分部署、版本冲突或空资源，暂停修改并显示原因。管理员确认后会再次核对目标，禁止把旧版文件还原到新包。管理器不会主动停止服务或代替 Windows 完成注册。

## Fast 和提示词

- Fast 支持新版按位置传参的模型菜单和网关环境清理流程。SDK 确认切换后再同步会话状态。保留手动关闭、组织策略、额度限制和远程会话的默认行为。实际回复速度查 `message.usage.speed`。
- Windows x64 CLI 2.1.355 依据文件长度和完整 SHA-256 识别。已验证 9 组、16 处文本以及 1 处快照标记。恢复会话时重新生成提示词快照，保留旧聊天消息。2.1.345 沿用 15 处旧记录。未知 AOT 构建只报告不支持。
- 设置 `CLAUDEPP_TEST_CLI` 指向官方 `claude.exe`，在仓库根目录执行下面的测试。需要 Node 和 Python，建议使用较短的临时目录。会话验证使用隔离配置、测试凭据和本机回环地址。

```powershell
node --test tools/test-fast-gateway.cjs
cargo test --manifest-path src-tauri/Cargo.toml --release --locked --lib promptblock::tests::real_cli_prompt_ -- --ignored --nocapture --test-threads=1
```

# Windows Desktop 19.9903.1.0 / CLI 2.1.345

## Fast Mode 升级

从 Claude++ 0.5.17 升到 0.5.18 后，需要更新已安装的原生 Fast 补丁。

1. 确认会话已保存并完全退出 Desktop，关闭旧版 Claude++。
2. 在 0.5.18 的「Fast Mode」页点「升级 Fast 补丁」，或在「功能增强」页保留原功能组合，点「应用更改」。按需确认 Windows 管理员提示。两个入口共用安装记录，手动移除 Fast 后自动修复会停止。
3. 重启 Desktop，在本机第三方 Code 会话的模型菜单中选择 Fast。单条回复以 `message.usage.speed` 为准，`fast` 表示加速，`standard` 表示标准速度。字段缺失时无法判断。「Fast Mode」页按回复去重汇总，菜单开关只能说明当前选择。

0.5.18 保留 0.5.17 在 Windows Desktop 18.35363.2 和 19.9903.1 上的原生开关。Desktop 19 会把旧启动器判断为下载不完整并重新安装 CLI。原生补丁保留下载校验、`.payload` 和 `.verified`，直接使用内置 CLI。

默认仅对本机第三方 Code 会话取消 Desktop 注入的 `CLAUDE_CODE_DISABLE_FAST_MODE=1`。启动参数未指定 Fast 时，0.5.18 使用 Desktop 已保存的偏好，并将选择同步给 SDK。明确的关闭选择和组织策略优先，保留 Cowork、SSH、WSL 和受管启动器的行为。

### 网关认证与预检

0.5.18 根据本机第三方 Code 网关的认证方式应用 [Claude Code 官方网关配置](https://code.claude.com/docs/en/fast-mode#use-fast-mode-behind-proxies-and-llm-gateways)。变量只设置在会话进程中，不复制凭证，不写入系统或用户全局环境。

| 网关认证方式 | 会话环境变量 | 客户端行为 |
|---|---|---|
| 仅使用 `ANTHROPIC_AUTH_TOKEN` | `CLAUDE_CODE_SKIP_FAST_MODE_ORG_CHECK=1` | 跳过仅凭 Token 无法完成的组织可用性预检 |
| 使用 `ANTHROPIC_API_KEY` | `CLAUDE_CODE_SKIP_FAST_MODE_NETWORK_ERRORS=1` | 预检因网络或网关配置未能完成时允许尝试 Fast，仍尊重组织明确禁用的响应 |

这两项只影响客户端预检，服务端仍决定 Fast 权限和计费。API 因组织禁用 Fast 而拒绝请求时，CLI 会关闭 Fast 并以标准速度重试。

### 旧版启动器迁移

若旧版留下两份不同的 CLI，先按提示词记录重建原文件并检查每一处差异。只有重建结果与当前 CLI 完全相同且已知规则可重现补丁，才迁移并更新记录。发现其他差异时保留两个文件。

## Windows 会话与 CLI 兼容性

2026-12-12 在 Windows x64 上验证 Claude++ 0.5.16。Desktop 使用 `Claude-3p`，同时保留的 `Claude-Data` 目录中有另一版 CLI。只读检查识别了 5 个原生功能入口和当前 Code 会话目录。Windows Code 目录继续独立存储。

- 主进程配置增加了分支返回和模拟器配置。预热函数新增 `onHost` 参数。Fast 状态的元数据读取与界面变量分属不同函数。
- 更新后若同一目录有两份逐字节相同的完整 CLI，识别为当前官方槽位未部署 wrapper。还原时拒绝用不同的旧副本覆盖完整的新文件。
- 内置 CLI 2.1.345 及自定义 Node 目录中的 npm CLI 2.1.336 都能发现。两份临时副本分别验证 9 组 15 处和 9 组 35 处匹配、启动与逐字节还原。详见[内置提示词对比](../claude-code-injected-prompts.md)。
- Rust release 测试通过 219 项，默认跳过 7 项专用样本测试。前端通过 33 项，TypeScript 检查通过。另行在样本上验证了 16 种主进程组合，以及 Desktop 副本中单项、全选、切换和完整还原。

测试没有改写已安装的 Desktop 或 CLI，没有向模型发出真实请求。功能入口和文件校验通过不能证明云端权限、计费、实际回复速度或某轮会话的完整提示词。下面保留 18.x 的历史验证记录与通用操作步骤。

## Windows Desktop 18.35363 / CLI 2.1.335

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

## Code 会话无法保存

在 Windows Desktop 19.9903.1.0 上复现过保存失败。日志中的 PlantDetectedError 指向旧版归一创建的组织目录联接，同一目录下的定时任务也可能写入失败。若仍有未保存的会话，请先保留窗口并备份内容。

只读报告的 codeStorage 显示当前选用的配置、联接数和可修复数。Windows Code 目录不参与手动和托盘归一，pendingMerges 应为 0。Desktop 退出后，在「存储归一」点击「修复保存目录」，重新扫描并检查可修复数。来源不明的联接需要另行核对。最后在 Desktop 里确认会话能正常保存，并检查日志是否再次出现相同的新错误。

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
