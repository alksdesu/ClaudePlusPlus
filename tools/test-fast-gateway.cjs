const test = require('node:test');
const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const fs = require('node:fs');
const http = require('node:http');
const os = require('node:os');
const path = require('node:path');
const { createInterface } = require('node:readline');

const cli = process.env.CLAUDEPP_TEST_CLI;
const model = 'claude-fable-5-2';
const marker = 'offline-fast-gateway-probe';
const loopback = '127.0.0.1';
const orgCheck = 'CLAUDE_CODE_SKIP_FAST_MODE_ORG_CHECK';
const networkErrors = 'CLAUDE_CODE_SKIP_FAST_MODE_NETWORK_ERRORS';

function isolatedEnv(root, origin, { apiKey, compatibility, disabled }) {
  const config = path.join(root, '.claude');
  fs.mkdirSync(config);
  fs.writeFileSync(path.join(config, '.claude.json'), JSON.stringify({ hasCompletedOnboarding: true }));
  const auth = apiKey ? 'ANTHROPIC_API_KEY' : 'ANTHROPIC_AUTH_TOKEN';
  const env = {
    HOME: root, USERPROFILE: root, APPDATA: root, LOCALAPPDATA: root,
    TEMP: root, TMP: root, TMPDIR: root, XDG_CONFIG_HOME: root, XDG_CACHE_HOME: root,
    CLAUDE_CONFIG_DIR: config, CLAUDE_SECURESTORAGE_CONFIG_DIR: config,
    CLAUDE_CODE_ENTRYPOINT: 'claude-desktop-3p', CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST: '1',
    CLAUDE_CODE_HOST_AUTH_ENV_VAR: auth, [auth]: 'offline-gateway-fixture',
    ANTHROPIC_BASE_URL: origin, HTTP_PROXY: origin, HTTPS_PROXY: origin, ALL_PROXY: origin, NO_PROXY: loopback,
    CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS: '1', CLAUDE_CODE_MODEL_CATALOG: '0',
    DISABLE_FEEDBACK_COMMAND: '1', CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL: '1',
    CLAUDE_CODE_DISABLE_AUTO_MEMORY: '1', DISABLE_AUTOUPDATER: '1', DISABLE_GROWTHBOOK: '1',
    DISABLE_TELEMETRY: '1', DISABLE_ERROR_REPORTING: '1', GIT_CONFIG_NOSYSTEM: '1',
    PATH: '/usr/bin:/bin',
  };
  if (process.platform === 'win32') {
    env.SystemRoot = process.env.SystemRoot;
    env.ComSpec = path.join(env.SystemRoot, 'System32', 'cmd.exe');
    const git = (process.env.PATH ?? '').split(path.delimiter).find(dir =>
      /^[A-Z]:[\\/].*git[\\/]cmd$/i.test(dir) && fs.existsSync(path.join(dir, '..', 'bin', 'bash.exe')));
    env.PATH = [path.dirname(env.ComSpec), env.SystemRoot, git].filter(Boolean).join(path.delimiter);
    if (git) env.CLAUDE_CODE_GIT_BASH_PATH = path.join(git, '..', 'bin', 'bash.exe');
  }
  if (compatibility) env[compatibility] = '1';
  if (disabled) env.CLAUDE_CODE_DISABLE_FAST_MODE = '1';
  return env;
}

function isUserProbe(message) {
  if (message.role !== 'user') return false;
  return message.content === marker || (Array.isArray(message.content) &&
    message.content.some(block => block.type === 'text' && block.text === marker));
}

function replyToProbe(res) {
  // Newer CLIs retry a 400 without optional features, including Fast.
  const usage = { input_tokens: 1, output_tokens: 0 };
  const message = { id: 'msg_offline', type: 'message', role: 'assistant', model, content: [], stop_reason: null, stop_sequence: null, usage };
  res.writeHead(200, { 'Content-Type': 'text/event-stream' });
  for (const event of [
    { type: 'message_start', message },
    { type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } },
    { type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text: 'ok' } },
    { type: 'content_block_stop', index: 0 },
    { type: 'message_delta', delta: { stop_reason: 'end_turn', stop_sequence: null }, usage: { output_tokens: 1 } },
    { type: 'message_stop' },
  ]) res.write(`event: ${event.type}\ndata: ${JSON.stringify(event)}\n\n`);
  res.end();
}

function offlineGateway() {
  const speeds = [];
  let blocked = 0;
  const server = http.createServer((req, res) => {
    const local = req.headers.host === `${loopback}:${server.address().port}` && req.url.startsWith('/');
    if (!local) blocked++;
    if (!local || req.method !== 'POST' || req.url.split('?')[0] !== '/v1/messages') {
      res.writeHead(403).end();
      return;
    }
    let body = '';
    req.setEncoding('utf8');
    req.on('data', chunk => {
      body += chunk;
      if (body.length > 8 * 1024 * 1024) req.destroy();
    });
    req.on('end', () => {
      try {
        const message = JSON.parse(body);
        // Background requests can quote the probe without being the user turn.
        if (message.model === model && Array.isArray(message.messages) && message.messages.some(isUserProbe)) {
          speeds.push(message.speed === 'fast' ? 'fast' : message.speed == null || message.speed === 'standard' ? 'standard' : 'unknown');
          return replyToProbe(res);
        }
      } catch {
        speeds.push('invalid');
      }
      res.writeHead(400, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ type: 'error', error: { type: 'invalid_request_error', message: 'Offline test' } }));
    });
  });
  // Requests to other hosts reach this rejecting proxy, never an upstream server.
  server.on('connect', (_, socket) => {
    blocked++;
    socket.end('HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n');
  });
  return { server, speeds, get blocked() { return blocked; } };
}

async function runSession(root, origin, options) {
  const args = [
    '-p', '--verbose', '--input-format', 'stream-json', '--output-format', 'stream-json', '--await-initialize',
    '--model', model + '[1m]', '--setting-sources', '', '--no-session-persistence', '--max-turns', '1',
    '--tools', '', '--strict-mcp-config', '--mcp-config', '{"mcpServers":{}}',
  ];
  args.push('--settings', JSON.stringify({ ultracode: true, fastMode: options.initial }));
  const child = spawn(cli, args, {
    cwd: root, env: isolatedEnv(root, origin, options), windowsHide: true, stdio: ['pipe', 'pipe', 'ignore'],
  });
  const closed = new Promise(resolve => child.once('close', resolve));
  const reader = createInterface({ input: child.stdout });
  let phase = 'initialize';
  let failure;
  function abort(reason) {
    failure ??= reason;
    child.kill();
  }
  const timer = setTimeout(() => abort('CLI timeout during ' + phase), 30000);
  child.on('error', () => abort('CLI failed to start'));
  child.stdin.on('error', () => abort('SDK input closed during ' + phase));
  function request(subtype, payload = {}) {
    phase = subtype;
    child.stdin.write(JSON.stringify({ type: 'control_request', request_id: subtype, request: { subtype, ...payload } }) + '\n');
  }
  reader.on('line', line => {
    let event;
    try { event = JSON.parse(line); } catch { return abort('Invalid SDK response'); }
    if (event?.type !== 'control_response' || event.response?.request_id !== phase) return;
    if (event.response.subtype !== 'success') return abort('SDK rejected ' + phase);
    if (phase === 'initialize' && options.toggle !== undefined) {
      return request('apply_flag_settings', { settings: { fastMode: options.toggle } });
    }
    phase = 'messages';
    child.stdin.end(JSON.stringify({
      type: 'user', session_id: '', parent_tool_use_id: null, message: { role: 'user', content: marker },
    }) + '\n');
  });
  request('initialize');
  const code = await closed;
  clearTimeout(timer);
  reader.close();
  assert.ifError(failure);
  assert.equal(phase, 'messages', `CLI exited during ${phase} (status ${code})`);
}

const cases = [
  ['Token-only gateway without compatibility', { initial: true, toggle: true }, 'standard'],
  ['Token-only gateway with only the network fallback', { initial: true, toggle: true, compatibility: networkErrors }, 'standard'],
  ['Fable with launch settings but no SDK selection', { initial: true, compatibility: orgCheck }, 'standard'],
  ['Token-only gateway with Fast on at launch and in SDK', { initial: true, toggle: true, compatibility: orgCheck }, 'fast'],
  ['Token-only gateway with Fast off after launch', { initial: true, toggle: false, compatibility: orgCheck }, 'standard'],
  ['Explicit disable wins over the gateway setting', { initial: true, toggle: true, compatibility: orgCheck, disabled: true }, 'standard'],
  ['Token-only gateway without a Fast selection', { compatibility: orgCheck }, 'standard'],
  ['Token-only gateway with Fast on after launch', { toggle: true, compatibility: orgCheck }, 'fast'],
  ['API key gateway with the network fallback', { initial: true, toggle: true, apiKey: true, compatibility: networkErrors }, 'fast'],
];

for (const [name, options, expected] of cases) {
  test(name, { skip: cli ? false : 'Set CLAUDEPP_TEST_CLI to an absolute CLI path' }, async () => {
    assert.ok(path.isAbsolute(cli) && !/^[\\/]{2}/.test(cli) && fs.statSync(cli, { throwIfNoEntry: false })?.isFile(), 'Invalid CLAUDEPP_TEST_CLI');
    const gateway = offlineGateway();
    const { server, speeds } = gateway;
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'claudepp-fast-'));
    try {
      server.listen(0, loopback);
      await once(server, 'listening');
      await runSession(root, `http://${loopback}:${server.address().port}`, options);
      assert.equal(gateway.blocked, 0, 'Blocked an unexpected proxy request');
      assert.ok(speeds.length, 'No matching /v1/messages request');
      for (const speed of speeds) assert.equal(speed, expected);
    } finally {
      server.close();
      server.closeAllConnections();
      fs.rmSync(root, { recursive: true, force: true, maxRetries: 5 });
    }
  });
}
