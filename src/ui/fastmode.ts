import type { FastModeStatus, RendererState } from "../state";
import type { NativeStatus } from "./native-features";

const rendererStates: Record<RendererState, { label: string; cls: string }> = {
  patched: { label: "已 patch", cls: "pill-registered" },
  outdated: { label: "补丁需更新", cls: "pill-pending" },
  pristine: { label: "官方原样", cls: "pill-pending" },
  mismatch: { label: "锚点失配", cls: "pill-tombstone" },
  notFound: { label: "未找到", cls: "pill-foreign" },
  unreadable: { label: "不可读", cls: "pill-foreign" },
  unsupported: { label: "当前未适配", cls: "pill-foreign" },
};

export function rendererPresentation(renderer: FastModeStatus["renderer"], nativeFast = false): { label: string; cls: string } {
  const state = rendererStates[renderer.state];
  if (nativeFast) {
    if (renderer.state === "patched") return { ...state, label: "原生 Fast 补丁已安装" };
    if (renderer.state === "outdated") return { ...state, label: "原生 Fast 补丁待升级" };
    if (renderer.state === "pristine") return { ...state, label: "原生 Fast 补丁未安装" };
    return state;
  }
  if (!renderer.native) return state;
  if (renderer.state === "patched") return { ...state, label: "原生开关已安装" };
  if (renderer.state === "pristine") return { ...state, label: "可在功能增强安装" };
  return state;
}

export function fastActions(fm: FastModeStatus, locked: boolean, status?: NativeStatus | null, identity?: string) {
  const { native, state } = fm.renderer;
  const legacy = fm.wrapper === "deployed" || fm.wrapper === "outdated";
  const installed = state === "patched" || state === "outdated";
  const blocked = locked || !fm.supported;
  if (fm.nativeFast) {
    const mac = fm.msixPath == null;
    const maintenance = status?.update;
    const pending = maintenance?.enabled && ["waitingForExit", "restoring", "awaitingUpdate", "waitingForReapply", "applying"].includes(maintenance.phase);
    const unavailable = blocked || (!installed && state !== "pristine")
      || (mac && (!status?.supportedFeatures.includes("fastModeStatus") || pending));
    const canSign = !mac || !!(status?.installation.canInstall
      && status.installation.identities.some(i => i.fingerprint === identity));
    const restoreOnly = mac && status?.installation.canRestore && status.selection.fastModeStatus
      && !Object.entries(status.selection).some(([key, enabled]) => enabled && key !== "fastModeStatus");
    const canRestore = installed || legacy || fm.wrapper === "broken" || fm.settings.installed;
    return {
      install: { label: state === "outdated" ? "升级 Fast 补丁" : canRestore ? "修复 Fast 补丁" : "安装 Fast 补丁", disabled: unavailable || !canSign },
      uninstall: { label: "还原 Fast 补丁", disabled: unavailable || !canRestore || (!canSign && !restoreOnly) },
    };
  }
  const label = native
    ? fm.settings.installed ? "修复 wrapper" : "安装 wrapper"
    : fm.settings.installed ? "修复 · 重新 patch" : "安装";
  return {
    install: { label, disabled: blocked },
    uninstall: { label: native ? "还原 wrapper" : "还原官方", disabled: blocked || !(legacy || (!native && installed)) },
  };
}

export function legacyCliPresentation(wrapper: FastModeStatus["wrapper"]) {
  if (wrapper === "absent") return { label: "无需启动器", cls: "pill-registered", note: "Desktop 直接启动内置 CLI。" };
  if (wrapper === "noCli") return { label: "未找到 CLI", cls: "pill-foreign", note: "首次启动 Code 会话后重新扫描。" };
  if (wrapper === "broken") return { label: "文件待核对", cls: "pill-tombstone", note: "请修复 Fast 补丁，核对旧启动器和 CLI 副本。" };
  return { label: "旧启动器待迁移", cls: "pill-pending", note: "请修复 Fast 补丁，恢复由 Desktop 直接启动内置 CLI。" };
}
