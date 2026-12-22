# macOS 提示词屏蔽

「提示词屏蔽」页支持原有 Bun 源码布局，以及本机验证过的 macOS CLI 2.1.345、2.1.354 AOT 构建。AOT 根据完整文件长度和 SHA-256 识别，版本号相同但文件不同也会拒绝修改；不依赖已被移除的 `// Version:` 注释。

AOT 使用等长常量覆写，保留执行代码和打包布局。2.1.354 的研发声明已拆成动态拼接，Fable 5.2 介绍也有文案变化，分别使用对应规则。状态扫描和实际应用共用规划与校验；有旧安装记录时也会重新检查更新后的文件。

原有备份和事务记录格式不变，应用仍先备份完整 CLI 应用，在临时副本上修改、重新签名并检查启动，成功后原子替换。还原验证修改结果和原始备份，恢复原始文件与签名。

## 会话快照

源码布局继续使用快照元数据标记。AOT 的快照类型与 `has_prompt_snapshot` 共用字符串池后缀，补丁只改这一处共享常量，将新快照类型改为 `cpp_snapshot_v1`，不修改其他日志、遥测或序列化表中的同名片段。

AOT 每次恢复会话会重新生成提示词快照，目前不复用新快照。旧聊天消息和旧快照保留；还原官方 CLI 后，恢复会话也会重新生成官方提示词。该行为已通过隔离会话和本机模拟接口验证。

## 验证

用原始 CLI 或已核验的原始备份作为输入；输出目录必须尚不存在：

```sh
CPP_MACOS_CLI_FIXTURE=/path/to/original/claude.app/Contents/MacOS/claude \
CPP_MACOS_CLI_OUTPUT=/tmp/promptblock-patched.app \
cargo test --manifest-path src-tauri/Cargo.toml \
  promptblock::macos::tests::real_cli_roundtrip -- --ignored

python3 -B tools/test_promptblock_macos.py \
  --original /path/to/original/claude.app/Contents/MacOS/claude \
  --patched /tmp/promptblock-patched.app/Contents/MacOS/claude
```

Rust 测试仅修改临时副本，覆盖状态识别、应用、重复应用、外部修改拒绝、签名检查、启动和逐字节还原。Python 测试使用隔离配置、虚构 key 和本机 HTTP 接口，检查 heron 两种来源、brook 字符串及模型/effort 映射、静态提示词、Haiku 指导保留、旧会话连续恢复、消息保留和官方 CLI 恢复。不会向模型发送真实请求。

源码布局的完整屏蔽测试可追加 `--snapshot-type prompt_snapshot --snapshot-stamp cppPromptBlock`。独立 heron 工具仍使用 [自己的测试](prompt-guard.md#验证)。
