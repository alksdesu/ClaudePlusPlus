# Claude++

[简体中文](README.md) · **English**

Share sessions between Claude Desktop and Claude Code CLI on the same machine, import Codex conversations, and turn on Fast Mode, Computer Use and other native features for a Desktop signed in with an API key.

![Tauri](https://img.shields.io/badge/built%20with-Tauri-blue) ![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS-informational) ![License](https://img.shields.io/badge/license-AGPL--3.0-green)

The interface is in Chinese; tab names below are given as they appear in the app.

## Why

Desktop keeps Code session metadata separately for every account and organization. Sign in through another channel or account and your earlier sessions disappear from the list; CLI sessions never show up in Desktop at all because they have no metadata. The transcripts themselves have always been shared (`~/.claude/projects/`); only the metadata is split.

## Features

| Feature | What it does |
|---|---|
| Unify storage | Windows and macOS keep separate Code directories and can repair legacy links. Cowork still supports unification and backups |
| Shared sessions | Register CLI sessions in Desktop and keep chatting; unregister them and `claude -r` still works in the CLI. Transcripts are never copied |
| Branch grouping | Groups rewind, resume and compact continuations and shows and registers the latest by default. Each fork keeps its own group, including later compactions |
| Codex import | Turns Codex-only conversations into Claude transcripts without duplicates on re-import; Codex's own sessions stay untouched |
| Preview | Click a session for a read-only preview; large sessions load only the last 300 messages |
| Delete and clean up | Delete a session on both sides, or clear the deletion markers Desktop leaves behind. Deleted transcripts go to the recycle bin |
| Fast Mode | Toggle Fast in the model menu. Availability depends on the model, account and provider |
| Prompt blocking | Blanks the restriction prompts Claude Code injects, leaving behavior guidance alone; covers bundled, native and npm CLIs on Windows and macOS, with restoration |
| Native features | Turns on features Desktop ships but keeps off in API-key mode; see below |
| Tray daemon | Unifies supported pools, skips Code directories on Windows and macOS, and puts Fast Mode back after Desktop or CLI updates |

## Native features

| Feature | Windows | macOS |
|---|:-:|:-:|
| Computer Use | ✓ | ✓ (with background mode) |
| Simplified and Traditional Chinese | ✓ | ✓ |
| Fast Mode toggle | ✓ | ✓ |
| CLI prewarming (experimental) | ✓ | ✓ |
| Simulators | Android | iOS / Android |

- Pick and apply them on 功能增强 (Native features), restore on 备份与恢复 (Backup and restore). Any combination works, and every change is rebuilt from the official backup.
- After installing, turn the matching switches on in Desktop's settings and complete the permission prompts yourself.
- Windows: applying and restoring need administrator approval; the patched exe loses its official signature until you restore; apply again after each Desktop update. The Android emulator needs a local Android SDK with the emulator installed.
- macOS: needs a valid code-signing identity in your keychain; ad-hoc signing does not work. Re-signing changes the app's identity, so you may have to sign in or grant permissions again. With 自动维护 Desktop 更新 (automatic update maintenance) on, features are reapplied once an update finishes; builds not yet supported stay official.
- macOS identifies newer entry points by code structure and supports both directory and ASAR resource layouts. If structure or integrity checks fail, installation stops and the official build is kept.
- If Desktop was modified elsewhere or a new build is not recognized, Claude++ refuses to change anything rather than guess.

## Getting started

1. Download from [Releases](https://github.com/alksdesu/ClaudePlusPlus/releases/latest). On Windows use the installer or the portable exe; on macOS (Apple silicon) open `Claude++.app`, which is unsigned, so right-click → Open the first time.
2. Check that your sessions are saved before quitting Claude Desktop completely. If a save warning is visible, keep the window open and back up unsaved content first.
3. Check 存储归一 (Unify storage). Use 修复保存目录 (Repair save directories) if a directory is marked 待修复. Unify other supported pools as needed.
4. Claude 会话 (Claude sessions): select CLI sessions and register them, then open the project in Desktop to continue.
5. Codex 导入 (Codex import): migrate in one click (quit Codex first), then register the results under Claude 会话.
6. Fast Mode: install; the bottom of the page shows whether recent replies actually ran fast.
7. 功能增强 (Native features): pick the native features you want and apply.

### Native Fast Mode

Save your sessions and quit Desktop before upgrading. Open Fast Mode and click 升级 Fast 补丁 (Upgrade Fast patch). Select a signing identity on macOS or approve the Windows administrator prompt if it appears. For a first install, click 安装 Fast 补丁 (Install Fast patch). You can also keep your selections in 功能增强 (Native features) and click 应用更改 (Apply changes). Both pages manage the same switch. Restoring Fast alone keeps your other features in place.

On supported macOS and Windows builds, the patch stops Desktop from adding `CLAUDE_CODE_DISABLE_FAST_MODE=1` by default to local third-party Code sessions. If the launch arguments omit Fast, Desktop uses your saved preference and passes it to the SDK. An explicit choice to turn Fast off takes precedence. Managed policies, managed launchers and remote sessions retain their settings.

Claude++ follows [Anthropic’s gateway guidance](https://code.claude.com/docs/en/fast-mode#use-fast-mode-behind-proxies-and-llm-gateways) for the Fast availability check. Local Code sessions using a third-party gateway get `CLAUDE_CODE_SKIP_FAST_MODE_ORG_CHECK=1` for token-only authentication or `CLAUDE_CODE_SKIP_FAST_MODE_NETWORK_ERRORS=1` for API key authentication. The patch sets these variables only for the session process, without copying credentials or changing the global environment. If the API rejects Fast because your organization has disabled it, the CLI turns Fast off and retries at standard speed.

Desktop builds with native Fast support run the bundled CLI directly. Older builds still use a launcher. On macOS, turning Fast off saves that choice in the session. Turning it back on lets the session follow Desktop preferences again. Migration checks the old launcher and prompt records. On macOS, it covers older versions and published slots in both profiles, migrating them together. Unfamiliar copies are preserved for review. Restart Desktop and select Fast in the model menu. Check the Fast Mode page for counts of unique replies, including Fable 5.2, or inspect a reply’s `usage.speed` for `fast` or `standard`.

On Windows and macOS, the Desktop 内置 label means Desktop manages CLI prewarming itself. Claude++ leaves the credential, CLI version and workspace checks in place.

## Desktop session save errors

If Desktop shows `Couldn’t save this session`, keep the window open and back up unsaved work. Check the active profile's `logs/main.log` on Windows or `~/Library/Logs/Claude/main.log` or `~/Library/Logs/Claude-3p/main.log` on macOS. If `PlantDetectedError` or `ENOTDIR` points to a directory link under `claude-code-sessions`, quit Desktop and use 修复保存目录 in 存储归一.

修复保存目录 only handles links with a matching `.bak-<timestamp>` sibling and a known regular Code directory as the target. It copies and verifies the current contents, replaces the link with a regular directory and keeps the original target and backup. Avoid running older Claude++ versions that could recreate the link.

Code lists no longer sync automatically across profiles on Windows or macOS. Claude++ uses log and directory modification times to choose the target. On macOS it also checks the active account and organization. Check the account and organization in Claude 会话 before making changes. For missing sessions, register existing CLI transcripts there or use `Help > Troubleshooting > Import Claude Code CLI Sessions` in Desktop. Directory repair cannot recover content that was never written to disk.

## Safety

- Nothing is written while Desktop or Codex is running.
- Unifying and migrating never modify transcripts; unifying keeps the original folders as `.bak-<timestamp>`; deletions go to the recycle bin.
- Desktop is backed up in full before any change, patched and verified on a copy before replacement, and can be restored if something fails midway.
- Fast can incur additional charges. The provider determines eligibility, billing and actual response speed.

## Build

Requires Node.js 20 or newer and Rust stable. The default Windows MSVC toolchain also needs Visual Studio Build Tools with Desktop development with C++ and the Windows SDK. Import the repository's [`.vsconfig`](.vsconfig) in the Microsoft installer to select the required MSVC x64/x86 and Windows 11 SDK components; installing Visual Studio Installer alone is not sufficient to compile.

```bash
npm install
npx tauri build
```

Always package with `npx tauri build`: an exe from plain `cargo build` loads the dev server and opens to a blank page. Run tests with `npm run check`, `npm run test:ui` and `cd src-tauri && cargo test`.

## Windows 18.x compatibility

0.5.14 discovers modern `%LOCALAPPDATA%\Claude-Data\claude_<publisher>\` profiles alongside legacy `Claude-3p` / `Claude` roots. Session discovery, storage unification, Fast wrappers and prompt blocking share these roots; the watcher attaches profiles created after startup.

Validated native feature combinations, the Fast toggle, built-in prewarming detection and prompt restoration on copies of Windows Desktop `19.56994.1.0` and bundled CLI `2.1.355`. If resources are empty, package registration is incomplete or the Cowork service points to a different version, finish the Windows app update and rescan. See [Windows compatibility validation](docs/windows-compatibility.md) for reproducible checks.

## Disclaimer

Unofficial tool that relies on Claude Desktop internals; some features may need an update after Desktop changes.

## License

AGPL-3.0-only
