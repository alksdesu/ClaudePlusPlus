const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const ts = require('typescript');

// Exercise the storage view without starting Tauri or its background watcher.
const source = fs.readFileSync(path.join(__dirname, '../src/main.ts'), 'utf8');
const file = ts.createSourceFile('main.ts', source, ts.ScriptTarget.Latest);
const names = ['shortId', 'anyDesktopRunning', 'comboStatus', 'renderUnify', 'repairCodeDirs'];
const view = file.statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name.text))
  .map(node => node.getText(file)).join('\n');
const js = ts.transpileModule(view, { compilerOptions: { target: ts.ScriptTarget.ES2022 } }).outputText;

function fixture() {
  const real = { pool: 'code', rootLabel: 'old', path: 'old', accountId: 'abc', orgId: 'def' };
  const linked = { ...real, path: 'current', rootLabel: 'current', isJunction: true, junctionTarget: 'old' };
  const plan = { pool: 'code', privateDirs: true, canonical: real, toMerge: [], repairable: [linked], foreignJunctions: [] };
  const state = { report: { combos: [real, linked] }, plans: [plan], running: [], busy: false };
  const calls = [];
  const ui = vm.createContext({
    state, esc: String, render() {}, toast() {}, refresh() {},
    invoke(name) { calls.push(name); return 1; },
  });
  vm.runInContext(js, ui);
  return { ui, state, calls, plan, linked };
}

test('legacy Code links require explicit repair with Desktop stopped', async () => {
  const { ui, state, calls } = fixture();
  state.running = [{ running: true, rootLabel: 'current' }];
  assert.match(ui.renderUnify(), /data-action="repair-code-dirs" disabled/);
  await ui.repairCodeDirs();
  assert.deepEqual(calls, []);
  state.running = [];
  assert.match(ui.renderUnify(), /修复保存目录（1）/);
  assert.match(ui.renderUnify(), /归一 Cowork（0）/);
  await ui.repairCodeDirs();
  assert.deepEqual(calls, ['repair_code_dirs']);
  assert.equal(state.busy, false);
});

test('unknown links and pools without a usable directory are never offered for repair', () => {
  const { ui, state, plan, linked } = fixture();
  plan.repairable = [];
  plan.foreignJunctions = [linked];
  for (const plans of [[plan], []]) {
    state.plans = plans;
    const html = ui.renderUnify();
    assert.match(html, /无法核实/);
    assert.doesNotMatch(html, /repair-code-dirs|已归一/);
  }
});
