const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const ts = require('typescript');

const source = fs.readFileSync(path.join(__dirname, '../src-tauri/src/computer_use/fast_status.rs'), 'utf8');
const replacement = source.match(/const AFTER: &str = r#"([\s\S]*?)"#;/)[1];
const expression = replacement.slice('rt='.length);
const display = (state, options = {}) => vm.runInNewContext(`(${expression})`, {
  _e: options.picked ?? null, E: options.remote ?? false, O: state,
  Se: options.credits ?? false, w: !options.draft && !options.remote,
  $e: options.agent, u: {}, t: options.draft ? undefined : {}, re: false,
  ie: options.preference ?? null, ne: options.config ?? false,
});

test('the original native selector receives the live local Fast state', () => {
  assert.equal(display('on'), true);
  assert.equal(display('off', { preference: true }), false);
  assert.equal(display('cooldown'), true);
  assert.equal(display('on', { credits: true }), false);
  assert.equal(display('on', { picked: false }), false);
  assert.equal(display('off', { picked: true }), true);
});

test('drafts, unknown states and remote sessions retain native behavior', () => {
  assert.equal(display('on', { draft: true }), false);
  assert.equal(display('on', { draft: true, preference: true }), true);
  assert.equal(display('on', { remote: true }), true);
  assert.equal(display('off', { remote: true, preference: true }), false);
  assert.equal(display(undefined, { preference: true }), true);
  assert.equal(display('unknown'), false);
});

test('the native widget is preserved; the status-only experiment is upgradeable', () => {
  assert.ok(source.includes('hash(status.as_bytes()) == STATUS_ORIGINAL'));
  assert.equal(source.includes('fs::write(visible_path'), false);
  assert.ok(source.includes('LEGACY'));
});

const uiSource = fs.readFileSync(path.join(__dirname, '../src/ui/fastmode.ts'), 'utf8');
const compiled = ts.transpileModule(uiSource, { compilerOptions: { module: ts.ModuleKind.CommonJS } }).outputText;
const context = { exports: {} };
vm.runInNewContext(compiled, context);
const label = (state, native) => context.exports.rendererPresentation({ state, native }).label;

test('native Fast availability points to feature installation on both platforms', () => {
  assert.equal(label('pristine', true), '可在功能增强安装');
  assert.equal(label('patched', true), '原生开关已安装');
  assert.equal(label('mismatch', true), '锚点失配');
  assert.equal(label('unsupported', true), '当前未适配');
  assert.equal(label('patched', false), '已 patch');
});

const mainSource = fs.readFileSync(path.join(__dirname, '../src/main.ts'), 'utf8');
const mainAst = ts.createSourceFile('main.ts', mainSource, ts.ScriptTarget.Latest, true);
const renderNodes = mainAst.statements.filter(n =>
  ts.isFunctionDeclaration(n) && n.name?.text === 'renderFastMode' ||
  ts.isVariableStatement(n) && n.declarationList.declarations.some(d => d.name.getText(mainAst) === 'WRAPPER_META')
).map(n => n.getText(mainAst)).join('\n');
const renderCode = ts.transpileModule(renderNodes + '\nglobalThis.renderUnderTest = renderFastMode;', { compilerOptions: { target: ts.ScriptTarget.ES2022 } }).outputText;
test('older Windows and macOS builds retain their platform-specific wrapper details and restoration', () => {
  const fm = { supported: true, wrapper: 'deployed', msixPath: 'C:\\WindowsApps\\Claude', renderer: { native: true, state: 'pristine', missingAnchors: [] }, settings: { installed: true }, speed: { fast: 0, standard: 0 } };
  const ui = { state: { fastmode: fm, busy: false }, anyDesktopRunning: () => false, esc: String, ...context.exports };
  vm.runInNewContext(renderCode, ui);
  const windows = ui.renderUnderTest();
  assert.ok(windows.includes('claude-real.exe'));
  assert.ok(windows.includes('可在功能增强安装'));
  assert.equal(windows.includes('软链'), false);
  fm.wrapper = 'outdated';
  assert.match(ui.renderUnderTest(), /data-action="fastmode-uninstall"\s*>还原 wrapper/);
  fm.wrapper = 'deployed';
  fm.msixPath = null;
  assert.ok(ui.renderUnderTest().includes('claude-real.app'));
  assert.ok(ui.renderUnderTest().includes('软链'));
});

function packedWindows() {
  const fm = {
    nativeFast: true, supported: true, wrapper: 'absent', msixPath: 'C:\\WindowsApps\\Claude',
    renderer: { native: true, state: 'pristine', missingAnchors: [] },
    settings: { installed: false, auto: true }, speed: { sessions: 1, fast: 0, standard: 0 }
  };
  const state = {
    fastmode: fm, busy: false, nativeScanning: false,
    native: { selection: { fastModeStatus: false, chinese: false }, installation: { running: false } },
    nativeDraft: { fastModeStatus: false, chinese: true }, nativeDirty: true, nativeConfirm: true,
  };
  const ui = { state, anyDesktopRunning: () => false, esc: String, ...context.exports };
  vm.runInNewContext(renderCode, ui);
  return { fm, state, ui };
}

test('packed Windows installs, upgrades and restores the native patch independently of the old launcher', () => {
  const { fm, state, ui } = packedWindows();
  let html = ui.renderUnderTest();
  assert.match(html, /data-action="fastmode-install"\s*>安装 Fast 补丁/);
  assert.match(html, /data-action="fastmode-uninstall" disabled/);
  assert.match(html, /CLAUDE_CODE_DISABLE_FAST_MODE=1/);
  assert.match(html, /无需启动器/);
  assert.match(html, /组织策略/);
  assert.doesNotMatch(html, /wrapper|claude-real|软链/i);
  fm.settings.installed = true;
  fm.settings.patchedCliVersion = 'stale-ledger';
  fm.wrapper = 'broken';
  html = ui.renderUnderTest();
  assert.match(html, /原生 Fast 补丁未安装/);
  assert.match(html, /文件待核对/);
  assert.doesNotMatch(html, /已安装|stale-ledger/);
  fm.renderer.state = 'outdated';
  fm.wrapper = 'deployed';
  html = ui.renderUnderTest();
  assert.match(html, /data-action="fastmode-install"\s*>升级 Fast 补丁/);
  assert.match(html, /旧启动器待迁移/);
  fm.renderer.state = 'patched';
  fm.wrapper = 'absent';
  fm.settings.installed = false;
  fm.speed = { sessions: 2, fast: 1, standard: 3 };
  html = ui.renderUnderTest();
  assert.match(html, /原生 Fast 补丁已安装/);
  assert.match(html, /data-action="fastmode-uninstall"\s*>还原 Fast 补丁/);
  assert.match(html, /Fable/);
  assert.match(html, /4 条回复/);
  assert.match(html, /fast 1.*standard 3/);
  state.watch = { pendingFastmode: true };
  fm.settings.installed = true;
  assert.match(ui.renderUnderTest(), /自动修复 Fast 补丁，可能需要管理员确认/);
  fm.settings.auto = false;
  assert.doesNotMatch(ui.renderUnderTest(), /Desktop 退出后会自动/);
});

test('macOS upgrades the native patch with a valid identity and preserves other features on removal', () => {
  const { fm, state, ui } = packedWindows();
  fm.msixPath = null;
  fm.renderer.state = 'outdated';
  fm.wrapper = 'deployed';
  state.native.supportedFeatures = ['fastModeStatus', 'chinese'];
  state.native.selection = { fastModeStatus: true, chinese: true };
  Object.assign(state.native.installation, {
    canInstall: true, canRestore: true, requiresSigning: true,
    identities: [{ fingerprint: 'cert', name: 'Developer & Test' }],
  });
  assert.match(ui.renderUnderTest(), /data-action="fastmode-install" disabled/);
  assert.match(ui.renderUnderTest(), /data-action="fastmode-uninstall" disabled/);
  state.signingIdentity = 'cert';
  const html = ui.renderUnderTest();
  assert.match(html, /data-action="fastmode-install"\s*>升级 Fast 补丁/);
  assert.match(html, /旧启动器待迁移/);
  assert.match(html, /Developer &amp; Test|Developer & Test/);
  assert.doesNotMatch(html, /UAC|管理员确认/);
  state.native.update = { enabled: true, phase: 'waitingForReapply' };
  assert.match(ui.renderUnderTest(), /data-action="fastmode-install" disabled/);
  state.native.update.phase = 'watching';
  state.native.selection.chinese = false;
  state.signingIdentity = '';
  assert.match(ui.renderUnderTest(), /data-action="fastmode-uninstall"\s*>还原 Fast 补丁/);
});

test('native Fast edits stay disabled while detection is incomplete or Desktop is running', () => {
  const { fm, state, ui } = packedWindows();
  const blocked = () => {
    const html = ui.renderUnderTest();
    assert.match(html, /data-action="fastmode-uninstall" disabled/);
    assert.match(html, /data-action="fastmode-install" disabled/);
  };
  fm.settings.installed = true;
  for (const status of ['mismatch', 'unreadable', 'notFound', 'unsupported']) {
    fm.renderer.state = status;
    blocked();
  }
  fm.renderer.state = 'patched';
  state.native.installation.running = true;
  blocked();
  state.native.installation.running = false;
  state.nativeScanning = true;
  blocked();
  state.nativeScanning = false;
  state.busy = true;
  blocked();
});
const refreshFunctions = mainAst.statements.filter(n => ts.isFunctionDeclaration(n) && ['refreshNative', 'refreshFastMode'].includes(n.name?.text)).map(n => n.getText(mainAst)).join('\n');
const refreshCode = ts.transpileModule(refreshFunctions + '\nglobalThis.refreshUnderTest = refreshNative;', { compilerOptions: { target: ts.ScriptTarget.ES2022 } }).outputText;
test('pending package registration blocks Fast controls and shows the Windows diagnostic', () => {
  const { fm, ui } = packedWindows();
  fm.supported = false;
  fm.renderer = { native: true, state: 'unreadable', missingAnchors: ['app.asar 为 0 字节'] };
  const html = ui.renderUnderTest();
  assert.match(html, /app\.asar 为 0 字节/);
  assert.doesNotMatch(html, /data-action="fastmode-(install|uninstall)"/);
});
test('a pending prewarm choice is removed when a new package manages it', async () => {
  const { state, ui, fm } = packedWindows();
  state.nativeDraft.prewarm = true;
  Object.assign(ui, {
    render() {},
    selectionChanged(a, b) { return Object.keys(a).some(key => a[key] !== b[key]); },
    async invoke(command) {
      if (command === 'fastmode_status') return fm;
      return { builtinPrewarm: true, selection: { prewarm: false, fastModeStatus: false, chinese: false },
        installation: { identities: [], appPath: 'new-package' } };
    },
  });
  vm.runInNewContext(refreshCode, ui);
  await ui.refreshUnderTest();
  assert.equal(state.nativeDraft.prewarm, false);
  assert.equal(state.nativeDraft.chinese, true);
  assert.equal(state.nativeDirty, true);
  assert.equal(state.nativeConfirm, false);
});
test('native rescans also refresh Fast status after install, removal and errors', async () => {
  const state = { nativeScanning: false, nativeDirty: false, signingIdentity: '', fastmode: { renderer: { state: 'pristine' } } };
  let rendererState = 'patched', failNative = false, failFast = false;
  const context = { state, render() {}, invoke: async command => {
    if (command === 'fastmode_status') {
      if (failFast) throw Error('unreadable');
      return { renderer: { state: rendererState, native: true } };
    }
    if (failNative) throw Error('native scan failed');
    return { selection: { fastModeStatus: rendererState === 'patched' }, installation: { identities: [] } };
  } };
  vm.runInNewContext(refreshCode, context);
  await context.refreshUnderTest();
  assert.equal(state.fastmode.renderer.state, 'patched');
  rendererState = 'pristine';
  await context.refreshUnderTest();
  assert.equal(state.fastmode.renderer.state, 'pristine');
  failNative = true;
  await context.refreshUnderTest();
  assert.equal(state.native, null);
  assert.equal(state.fastmode.renderer.state, 'pristine');
  failFast = true;
  await context.refreshUnderTest();
  assert.equal(state.fastmode, null);
  assert.equal(state.nativeScanning, false);
});

test('Fast commands rescan the native selection and preserve unrelated pending changes', async () => {
  const { fm, state, ui } = packedWindows();
  const calls = [];
  const messages = [];
  let installed = false;
  Object.assign(ui, {
    render() {}, toast(message) { messages.push(message); },
    refresh() { return ui.refreshUnderTest(); },
    selectionChanged(a, b) { return Object.keys(a).some(key => a[key] !== b[key]); },
    async invoke(command) {
      calls.push(command);
      switch (command) {
        case 'fastmode_install':
        case 'fastmode_uninstall':
          installed = command === 'fastmode_install';
          return { renderer: 'done', wrapper: '' };
        case 'native_features_status':
          return { selection: { fastModeStatus: installed, chinese: false }, installation: { identities: [], running: false } };
        case 'fastmode_status':
          return { ...fm, renderer: { ...fm.renderer, state: installed ? 'patched' : 'pristine' } };
        case 'promptblock_status':
          return { installs: [] };
        default:
          throw Error(command);
      }
    },
  });
  const action = mainAst.statements.find(n => ts.isFunctionDeclaration(n) && n.name?.text === 'doFastMode');
  vm.runInNewContext(refreshCode + '\n' + ts.transpileModule(action.getText(mainAst), { compilerOptions: { target: ts.ScriptTarget.ES2022 } }).outputText, ui);
  await ui.doFastMode('uninstall');
  assert.deepEqual(calls, []);
  for (const operation of ['install', 'uninstall']) {
    await ui.doFastMode(operation);
    assert.equal(state.busy, false);
    assert.equal(state.nativeConfirm, false);
    assert.equal(state.nativeDirty, true);
    assert.equal(state.nativeDraft.chinese, true);
    assert.equal(state.nativeDraft.fastModeStatus, operation === 'install');
    assert.equal(state.native.selection.fastModeStatus, operation === 'install');
    assert.equal(state.fastmode.renderer.state, operation === 'install' ? 'patched' : 'pristine');
    assert.deepEqual(calls.splice(0), ['fastmode_' + operation, 'native_features_status', 'fastmode_status', 'promptblock_status']);
  }
  assert.deepEqual(messages, ['done', 'done']);
  installed = true;
  await ui.refreshUnderTest();
  assert.equal(state.nativeDraft.fastModeStatus, true);
  assert.equal(state.nativeDraft.chinese, true);
});

const archiveSource = fs.readFileSync(path.join(__dirname, '../src-tauri/src/computer_use/asar.rs'), 'utf8');
const nativeAnchor = (number, side) => archiveSource.match(new RegExp(`const FAST_${number}_${side}: &str = r#"([\\s\\S]*?)"#;`))[1];
test('the complete 3p catalog pipeline preserves the original native Fast definition', () => {
  const fast = { type: 'toggle', name: 'Fast mode', options: [{ id: 'fast', name: 'Enable fast mode', selector_label: 'Fast' }, { id: 'off', name: 'Off' }] };
  const input = { id: 'claude-opus-5-5', name: 'Opus 5.5', fast_mode: fast, thinking: { type: 'effort' } };
  const parse = side => vm.runInNewContext(`(() => { let n={};${nativeAnchor(0, side)}if(e[t]&&typeof e[t]==='object')n[t]=e[t];return n;})()`, { e: input });
  const project = (t, side) => vm.runInNewContext(`(() => { let n={};${nativeAnchor(3, side)};})()`, { t, ww: x => x && typeof x === 'object' ? x : undefined, o9t: x => x });
  const emit = (s, t, side) => vm.runInNewContext(`(() => { let ${nativeAnchor(1, side)}unused:0};return g;})()`, { s, t, i: input, f: input.name, h: '', e: {}, Xw: () => input.thinking });
  assert.equal(emit(project(parse('BEFORE'), 'BEFORE'), 'code', 'BEFORE').fast_mode, undefined);
  assert.equal(emit(project(parse('AFTER'), 'BEFORE'), 'code', 'AFTER').fast_mode, undefined);
  const projected = project(parse('AFTER'), 'AFTER');
  assert.deepEqual(JSON.parse(JSON.stringify(emit(projected, 'code', 'AFTER').fast_mode)), fast);
  assert.equal(emit(projected, 'chat', 'AFTER').fast_mode, undefined);
});

test('native Fast availability keeps code policy and local-spawn restrictions', () => {
  const expression = nativeAnchor(2, 'AFTER').split(':').slice(1).join(':');
  const availability = (enabled, local) => vm.runInNewContext(expression, { n: enabled, iw: () => ({ allowsLocalSpawn: local }), t: allowed => allowed ? 'available' : 'blocked_by_org_admin' });
  assert.equal(availability(true, true), 'available');
  assert.equal(availability(false, true), 'blocked_by_org_admin');
  assert.equal(availability(true, false), 'blocked_by_org_admin');
});
