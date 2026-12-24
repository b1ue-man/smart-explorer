import assert from 'node:assert/strict';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { SessionPool, PoolCapacityError } from './session-pool.mjs';
import { StdioMcpChild } from './stdio-child.mjs';
import { fileURLToPath } from 'node:url';
import { createBridgeServer, loadConfigFromEnv } from './http-bridge.mjs';

const TEST_DIR = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(TEST_DIR, '..', '..');
const TEST_TOKEN = 'test-secret-token-for-mcp-http-bridge-12345';

const FAKE_MCP_CHILD_SOURCE = `
import fs from 'node:fs';
import readline from 'node:readline';

const spawnLog = process.env.FAKE_SPAWN_LOG;
if (spawnLog) {
  fs.appendFileSync(spawnLog, String(process.pid) + '\\n', 'utf8');
}
const failMarker = process.env.FAKE_FAIL_ONCE_MARKER;
if (failMarker && !fs.existsSync(failMarker)) {
  fs.writeFileSync(failMarker, String(process.pid));
  process.exit(17);
}
if (process.env.FAKE_ALWAYS_FAIL_INIT === '1') {
  process.exit(19);
}

let clientInfo = null;
let workRoot = null;
const slowTimers = new Map();
const cancelledIds = [];

function send(obj) {
  process.stdout.write(JSON.stringify(obj) + '\\n');
}

const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
rl.on('line', (line) => {
  const trimmed = line.trim();
  if (!trimmed) return;
  const msg = JSON.parse(trimmed);
  if (msg.id === undefined) {
    if (msg.method === 'notifications/cancelled') {
      const reqId = msg.params?.requestId;
      cancelledIds.push(reqId);
      const timer = slowTimers.get(reqId);
      if (timer) {
        clearTimeout(timer);
        slowTimers.delete(reqId);
        send({
          jsonrpc: '2.0',
          id: reqId,
          result: {
            structuredContent: { cancelled: true, cancelledRequestId: reqId, pid: process.pid },
            content: [{ type: 'text', text: JSON.stringify({ cancelled: true, cancelledRequestId: reqId }) }],
          },
        });
      }
    }
    return;
  }
  if (msg.method === 'initialize') {
    clientInfo = msg.params?.clientInfo || null;
    send({
      jsonrpc: '2.0',
      id: msg.id,
      result: {
        protocolVersion: '2025-03-26',
        capabilities: { tools: {} },
        serverInfo: { name: 'fake-se-mcp', version: '0.0.1' },
      },
    });
    return;
  }
  if (msg.method === 'tools/list') {
    send({ jsonrpc: '2.0', id: msg.id, result: { tools: [{ name: 'whoami' }, { name: 'set_root' }] } });
    return;
  }
  if (msg.method === 'tools/call') {
    const name = msg.params?.name;
    const args = msg.params?.arguments || {};
    if (name === 'set_root') {
      workRoot = args.target ?? null;
      send({
        jsonrpc: '2.0',
        id: msg.id,
        result: { structuredContent: { pid: process.pid, root: workRoot, clientInfo } },
      });
      return;
    }
    if (name === 'whoami') {
      send({
        jsonrpc: '2.0',
        id: msg.id,
        result: {
          structuredContent: {
            pid: process.pid,
            root: workRoot,
            clientInfo,
            cancelledIds: [...cancelledIds],
          },
        },
      });
      return;
    }
    if (name === 'slow') {
      const delayMs = Number(args.delayMs || 300);
      const reqId = msg.id;
      const timer = setTimeout(() => {
        slowTimers.delete(reqId);
        send({
          jsonrpc: '2.0',
          id: reqId,
          result: { structuredContent: { pid: process.pid, delayed: delayMs, cancelled: false } },
        });
      }, delayMs);
      slowTimers.set(reqId, timer);
      return;
    }
    if (name === 'crash') {
      process.exit(42);
    }
    send({
      jsonrpc: '2.0',
      id: msg.id,
      result: { structuredContent: { pid: process.pid, echo: name, args } },
    });
    return;
  }
  send({ jsonrpc: '2.0', id: msg.id, error: { code: -32601, message: 'Method not found' } });
});
rl.on('close', () => {
  for (const timer of slowTimers.values()) clearTimeout(timer);
  process.exit(0);
});
`;

function rmTempDir(dir) {
  fs.rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 50 });
}

function readSpawnCount(logPath) {
  if (!fs.existsSync(logPath)) return 0;
  return fs.readFileSync(logPath, 'utf8').trim().split(/\r?\n/).filter(Boolean).length;
}

async function waitForSpawnCount(logPath, expectedMin, timeoutMs = 5_000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (readSpawnCount(logPath) >= expectedMin) return;
    await new Promise((resolve) => setTimeout(resolve, 15));
  }
  throw new Error(`Timed out waiting for spawn count >= ${expectedMin} in ${logPath} (got ${readSpawnCount(logPath)})`);
}

function createSilentLogger() {
  return { log() {}, error() {}, warn() {} };
}

async function startBridge(options) {
  const bridge = createBridgeServer({
    token: TEST_TOKEN,
    prewarmDefault: false,
    logger: createSilentLogger(),
    ...options,
  });
  await new Promise((resolve) => bridge.server.listen(0, '127.0.0.1', resolve));
  const addr = bridge.server.address();
  const baseUrl = `http://127.0.0.1:${addr.port}`;
  return { bridge, baseUrl };
}

function makeIsolatedEnv(baseDir, extra = {}) {
  const dirs = ['home', 'data', 'config', 'state', 'runtime', 'codex', 'claude'];
  for (const name of dirs) {
    fs.mkdirSync(path.join(baseDir, name), { recursive: true });
  }
  return {
    ...process.env,
    HOME: path.join(baseDir, 'home'),
    USERPROFILE: path.join(baseDir, 'home'),
    XDG_DATA_HOME: path.join(baseDir, 'data'),
    XDG_CONFIG_HOME: path.join(baseDir, 'config'),
    XDG_STATE_HOME: path.join(baseDir, 'state'),
    XDG_RUNTIME_DIR: path.join(baseDir, 'runtime'),
    APPDATA: path.join(baseDir, 'data'),
    LOCALAPPDATA: path.join(baseDir, 'data'),
    CODEX_HOME: path.join(baseDir, 'codex'),
    CLAUDE_CONFIG_DIR: path.join(baseDir, 'claude'),
    ...extra,
  };
}

async function postMcp(baseUrl, body, headers = {}) {
  const res = await fetch(`${baseUrl}/mcp`, {
    method: 'POST',
    headers: {
      Authorization: `Bearer ${TEST_TOKEN}`,
      'Content-Type': 'application/json',
      ...headers,
    },
    body: typeof body === 'string' ? body : JSON.stringify(body),
  });
  const text = await res.text();
  let json = null;
  if (text) {
    try {
      json = JSON.parse(text);
    } catch {
      json = null;
    }
  }
  return { status: res.status, headers: res.headers, text, json };
}

async function deleteMcp(baseUrl, headers = {}) {
  const res = await fetch(`${baseUrl}/mcp`, {
    method: 'DELETE',
    headers: {
      Authorization: `Bearer ${TEST_TOKEN}`,
      ...headers,
    },
  });
  const text = await res.text();
  return { status: res.status, headers: res.headers, text };
}

function resolveSeBinary() {
  const fromEnv = process.env.TEST_SE_BIN;
  if (fromEnv) {
    assert.ok(fs.existsSync(fromEnv), `TEST_SE_BIN does not exist: ${fromEnv}`);
    return fromEnv;
  }
  const exe = process.platform === 'win32' ? 'se.exe' : 'se';
  const candidate = path.join(REPO_ROOT, 'native', 'target', 'debug', exe);
  assert.ok(
    fs.existsSync(candidate),
    `Set TEST_SE_BIN or build development se binary at ${candidate}`,
  );
  return candidate;
}

function writeFakeChild(tmpDir) {
  const scriptPath = path.join(tmpDir, 'fake-mcp-child.mjs');
  fs.writeFileSync(scriptPath, FAKE_MCP_CHILD_SOURCE, 'utf8');
  return scriptPath;
}

test('parallel multi-session WorkRoot isolation against real se mcp', async () => {
  const seBin = resolveSeBinary();
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'se-bridge-real-'));
  const rootA = path.join(tmpDir, 'root-alpha');
  const rootB = path.join(tmpDir, 'root-beta');
  fs.mkdirSync(rootA, { recursive: true });
  fs.mkdirSync(rootB, { recursive: true });
  fs.writeFileSync(path.join(rootA, 'marker.txt'), 'FROM_ALPHA\n', 'utf8');
  fs.writeFileSync(path.join(rootA, 'only_alpha.txt'), 'a\n', 'utf8');
  fs.writeFileSync(path.join(rootB, 'marker.txt'), 'FROM_BETA\n', 'utf8');
  fs.writeFileSync(path.join(rootB, 'only_beta.txt'), 'b\n', 'utf8');

  const childEnv = makeIsolatedEnv(path.join(tmpDir, 'isolated-home'));
  const { bridge, baseUrl } = await startBridge({
    seBin,
    childEnv,
    preserveXdg: true,
    maxSessions: 8,
    idleTtlMs: 60_000,
    shutdownGraceMs: 10_000,
  });

  try {
    const callTool = async (headers, id, name, args = {}) => {
      const resp = await postMcp(
        baseUrl,
        { jsonrpc: '2.0', id, method: 'tools/call', params: { name, arguments: args } },
        headers,
      );
      assert.equal(resp.status, 200, `HTTP error for ${name}: ${resp.text}`);
      assert.ok(resp.json && !resp.json.error, `JSON-RPC error for ${name}: ${resp.text}`);
      return { resp, structured: resp.json.result.structuredContent, isError: resp.json.result.isError };
    };

    const alphaHeaders = { 'X-CH-Agent-Session-Id': 'sess-alpha' };
    const betaHeaders = { 'X-CH-Agent-Session-Id': 'sess-beta' };

    // 1. Concurrent cold-start root set on two parallel sessions.
    const [setA, setB] = await Promise.all([
      callTool(alphaHeaders, 1, 'root', { action: 'set', target: rootA }),
      callTool(betaHeaders, 1, 'root', { action: 'set', target: rootB }),
    ]);
    assert.equal(setA.isError, false);
    assert.equal(setB.isError, false);
    assert.equal(setA.structured.root, rootA);
    assert.equal(setB.structured.root, rootB);
    assert.equal(setA.resp.headers.get('mcp-session-id'), 'sess-alpha');
    assert.equal(setB.resp.headers.get('mcp-session-id'), 'sess-beta');

    // 2. Interleaved parallel root show / list / read / write rounds.
    for (let round = 0; round < 3; round += 1) {
      const [showA, showB, listA, listB, readA, readB] = await Promise.all([
        callTool(alphaHeaders, `show-a-${round}`, 'root', { action: 'show' }),
        callTool(betaHeaders, `show-b-${round}`, 'root', { action: 'show' }),
        callTool(alphaHeaders, `list-a-${round}`, 'list', { target: '.' }),
        callTool(betaHeaders, `list-b-${round}`, 'list', { target: '.' }),
        callTool(alphaHeaders, `read-a-${round}`, 'read', { target: 'marker.txt' }),
        callTool(betaHeaders, `read-b-${round}`, 'read', { target: 'marker.txt' }),
      ]);
      assert.equal(showA.structured.root, rootA);
      assert.equal(showB.structured.root, rootB);
      const namesA = listA.structured.entries.map((e) => e.name);
      const namesB = listB.structured.entries.map((e) => e.name);
      assert.ok(namesA.includes('only_alpha.txt') && !namesA.includes('only_beta.txt'));
      assert.ok(namesB.includes('only_beta.txt') && !namesB.includes('only_alpha.txt'));
      assert.equal(readA.structured.content, 'FROM_ALPHA\n');
      assert.equal(readB.structured.content, 'FROM_BETA\n');
    }

    const [writeA, writeB] = await Promise.all([
      callTool(alphaHeaders, 'w-a', 'write', { target: 'written.txt', content: 'alpha-only' }),
      callTool(betaHeaders, 'w-b', 'write', { target: 'written.txt', content: 'beta-only' }),
    ]);
    assert.equal(writeA.isError, false);
    assert.equal(writeB.isError, false);
    assert.equal(fs.readFileSync(path.join(rootA, 'written.txt'), 'utf8'), 'alpha-only');
    assert.equal(fs.readFileSync(path.join(rootB, 'written.txt'), 'utf8'), 'beta-only');

    // 3. Clearing root on beta never clears alpha.
    const clearB = await callTool(betaHeaders, 'clear-b', 'root', { action: 'clear' });
    assert.equal(clearB.structured.root, null);
    const [alphaAfterClear, betaRelAfterClear] = await Promise.all([
      callTool(alphaHeaders, 'read-a-after', 'read', { target: 'marker.txt' }),
      callTool(betaHeaders, 'read-b-after', 'read', { target: 'marker.txt' }),
    ]);
    assert.equal(alphaAfterClear.isError, false);
    assert.equal(alphaAfterClear.structured.content, 'FROM_ALPHA\n');
    assert.equal(betaRelAfterClear.isError, true);

    // 4. DELETE beta shuts down beta child while alpha keeps working with rootA.
    const delB = await deleteMcp(baseUrl, betaHeaders);
    assert.equal(delB.status, 204);
    const alphaStillAlive = await callTool(alphaHeaders, 'show-a-final', 'root', { action: 'show' });
    assert.equal(alphaStillAlive.structured.root, rootA);

    // 5. Anti-aliasing: shared Mcp-Session-Id but distinct X-CH-Agent-Session-Id stay isolated.
    const alias1 = { 'Mcp-Session-Id': 'shared-gw-session', 'X-CH-Agent-Session-Id': 'ch-one' };
    const alias2 = { 'Mcp-Session-Id': 'shared-gw-session', 'X-CH-Agent-Session-Id': 'ch-two' };
    await Promise.all([
      callTool(alias1, 'a1-set', 'root', { action: 'set', target: rootA }),
      callTool(alias2, 'a2-set', 'root', { action: 'set', target: rootB }),
    ]);
    const [a1Show, a2Show] = await Promise.all([
      callTool(alias1, 'a1-show', 'root', { action: 'show' }),
      callTool(alias2, 'a2-show', 'root', { action: 'show' }),
    ]);
    assert.equal(a1Show.structured.root, rootA);
    assert.equal(a2Show.structured.root, rootB);

    // 6. __default__ header roundtrip & idempotent DELETE no-op (Tor 1 A-03 / Tor 2 B-02).
    const defSet = await callTool({}, 'def-set', 'root', { action: 'set', target: rootA });
    const returnedDefaultId = defSet.resp.headers.get('mcp-session-id');
    assert.ok(returnedDefaultId);
    const defShow = await callTool({ 'Mcp-Session-Id': returnedDefaultId }, 'def-show', 'root', { action: 'show' });
    assert.equal(defShow.structured.root, rootA);
    assert.equal(defShow.resp.headers.get('mcp-session-id'), returnedDefaultId);
    const delDefaultEmpty = await deleteMcp(baseUrl, {});
    assert.equal(delDefaultEmpty.status, 204);
    const delDefaultReturned = await deleteMcp(baseUrl, { 'Mcp-Session-Id': returnedDefaultId });
    assert.equal(delDefaultReturned.status, 204);
    const defShowAfterDelete = await callTool(
      { 'Mcp-Session-Id': returnedDefaultId },
      'def-show-after-del',
      'root',
      { action: 'show' },
    );
    assert.equal(defShowAfterDelete.structured.root, rootA);
  } finally {
    await bridge.close('test_done');
    const mcpDir = path.join(tmpDir, 'isolated-home', 'data', 'smart_explorer', 'mcp');
    const sessionsDir = path.join(mcpDir, 'sessions');
    assert.ok(
      fs.existsSync(path.join(mcpDir, 'sessions.lock')),
      'Expected sibling sessions.lock beside isolated mcp/sessions directory',
    );
    if (fs.existsSync(sessionsDir)) {
      const remaining = fs.readdirSync(sessionsDir);
      assert.deepEqual(remaining, [], `Expected empty sessions dir after shutdown, found: ${remaining}`);
    }
    rmTempDir(tmpDir);
  }
});

test('header precedence, initialize minting, clientInfo forwarding and spawn deduplication', async () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'se-bridge-prec-'));
  const fakeChild = writeFakeChild(tmpDir);
  const { bridge, baseUrl } = await startBridge({
    seBin: process.execPath,
    seArgs: [fakeChild],
    maxSessions: 8,
    idleTtlMs: 60_000,
    shutdownGraceMs: 1_000,
  });

  try {
    // Two clients calling initialize without session header get distinct minted sessions + clientInfo.
    const [init1, init2] = await Promise.all([
      postMcp(baseUrl, {
        jsonrpc: '2.0',
        id: 1,
        method: 'initialize',
        params: { protocolVersion: '2025-06-18', clientInfo: { name: 'claude-code', version: '2.1' } },
      }),
      postMcp(baseUrl, {
        jsonrpc: '2.0',
        id: 2,
        method: 'initialize',
        params: { protocolVersion: '2025-03-26', clientInfo: { name: 'codex-mcp-client', version: '1.0' } },
      }),
    ]);
    assert.equal(init1.status, 200);
    assert.equal(init2.status, 200);
    const sid1 = init1.headers.get('mcp-session-id');
    const sid2 = init2.headers.get('mcp-session-id');
    assert.ok(sid1 && sid2 && sid1 !== sid2);
    assert.equal(init1.json.result.protocolVersion, '2025-06-18');
    assert.equal(init2.json.result.protocolVersion, '2025-03-26');

    const [who1, who2] = await Promise.all([
      postMcp(baseUrl, { jsonrpc: '2.0', id: 3, method: 'tools/call', params: { name: 'whoami' } }, { 'Mcp-Session-Id': sid1 }),
      postMcp(baseUrl, { jsonrpc: '2.0', id: 4, method: 'tools/call', params: { name: 'whoami' } }, { 'Mcp-Session-Id': sid2 }),
    ]);
    assert.notEqual(who1.json.result.structuredContent.pid, who2.json.result.structuredContent.pid);
    assert.equal(who1.json.result.structuredContent.clientInfo.name, 'claude-code');
    assert.equal(who2.json.result.structuredContent.clientInfo.name, 'codex-mcp-client');

    // 5 concurrent first requests on the same X-CH-Agent-Session-Id share exactly 1 spawned child.
    const burst = await Promise.all(
      Array.from({ length: 5 }, (_, idx) =>
        postMcp(
          baseUrl,
          { jsonrpc: '2.0', id: `burst-${idx}`, method: 'tools/call', params: { name: 'whoami' } },
          { 'X-CH-Agent-Session-Id': 'burst-sess' },
        ),
      ),
    );
    const pids = new Set(burst.map((r) => r.json.result.structuredContent.pid));
    assert.equal(pids.size, 1);

    // Duplicate identical header value accepted, conflicting comma header rejected with 400.
    const dupOk = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: 10, method: 'tools/call', params: { name: 'whoami' } },
      { 'X-CH-Agent-Session-Id': 'burst-sess, burst-sess' },
    );
    assert.equal(dupOk.status, 200);
    assert.equal(dupOk.json.result.structuredContent.pid, [...pids][0]);

    for (const badVal of ['a, b', 'has space', 'x'.repeat(129), '']) {
      const bad = await postMcp(
        baseUrl,
        { jsonrpc: '2.0', id: 11, method: 'ping' },
        { 'X-CH-Agent-Session-Id': badVal },
      );
      assert.equal(bad.status, 400, `Expected 400 for header value ${JSON.stringify(badVal)}`);
      assert.equal(bad.json.error.code, -32600);
    }
  } finally {
    await bridge.close('test_done');
    rmTempDir(tmpDir);
  }
});

test('pool cap, LRU eviction, 503 in-flight protection, and notifications/cancelled id mapping', async () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'se-bridge-pool-'));
  const fakeChild = writeFakeChild(tmpDir);
  let clock = 10_000;
  const { bridge, baseUrl } = await startBridge({
    seBin: process.execPath,
    seArgs: [fakeChild],
    maxSessions: 2,
    idleTtlMs: 60_000,
    reaperIntervalMs: 60_000,
    shutdownGraceMs: 1_000,
    now: () => clock,
  });

  try {
    // Open s1 (t=10_000) and s2 (t=11_000).
    const r1 = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'set_root', arguments: { target: '/r1' } } },
      { 'X-CH-Agent-Session-Id': 's1' },
    );
    clock = 11_000;
    const r2 = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: 2, method: 'tools/call', params: { name: 'set_root', arguments: { target: '/r2' } } },
      { 'X-CH-Agent-Session-Id': 's2' },
    );
    assert.equal(r1.status, 200);
    assert.equal(r2.status, 200);
    const pid2 = r2.json.result.structuredContent.pid;

    // Invalid empty batch MUST NOT evict s1 or s2 (Tor 1 A-04).
    const emptyBatch = await postMcp(baseUrl, [], { 'X-CH-Agent-Session-Id': 's3' });
    assert.equal(emptyBatch.status, 400);
    assert.equal(emptyBatch.json.error.code, -32600);
    assert.equal(bridge.pool.sessions.has('ch:s1'), true);
    assert.equal(bridge.pool.sessions.has('ch:s2'), true);

    // Opening s3 evicts LRU idle session s1, keeping s2 alive with /r2.
    clock = 12_000;
    const r3 = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: 3, method: 'tools/call', params: { name: 'set_root', arguments: { target: '/r3' } } },
      { 'X-CH-Agent-Session-Id': 's3' },
    );
    assert.equal(r3.status, 200);
    assert.equal(bridge.pool.sessions.has('ch:s1'), false);
    assert.equal(bridge.pool.sessions.has('ch:s2'), true);
    const r2Check = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: 4, method: 'tools/call', params: { name: 'whoami' } },
      { 'X-CH-Agent-Session-Id': 's2' },
    );
    assert.equal(r2Check.json.result.structuredContent.pid, pid2);
    assert.equal(r2Check.json.result.structuredContent.root, '/r2');

    // When both s2 and s3 are simultaneously in-flight, s4 gets HTTP 503 (-32000) without killing s2/s3.
    const slow2Promise = postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: 'slow-client-2', method: 'tools/call', params: { name: 'slow', arguments: { delayMs: 5_000 } } },
      { 'X-CH-Agent-Session-Id': 's2' },
    );
    const slow3Promise = postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: 'slow-client-3', method: 'tools/call', params: { name: 'slow', arguments: { delayMs: 5_000 } } },
      { 'X-CH-Agent-Session-Id': 's3' },
    );
    await new Promise((resolve) => setTimeout(resolve, 150));

    const capHit = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: 'cap-4', method: 'tools/call', params: { name: 'whoami' } },
      { 'X-CH-Agent-Session-Id': 's4' },
    );
    assert.equal(capHit.status, 503);
    assert.equal(capHit.headers.get('retry-after'), '2');
    assert.equal(capHit.json.id, 'cap-4');
    assert.equal(capHit.json.error.code, -32000);

    // Send notifications/cancelled with client requestId -> translated to internalId in child (Tor 1 F-01).
    const cancel2 = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', method: 'notifications/cancelled', params: { requestId: 'slow-client-2', reason: 'user' } },
      { 'X-CH-Agent-Session-Id': 's2' },
    );
    assert.equal(cancel2.status, 202);
    const cancel3 = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', method: 'notifications/cancelled', params: { requestId: 'slow-client-3', reason: 'user' } },
      { 'X-CH-Agent-Session-Id': 's3' },
    );
    assert.equal(cancel3.status, 202);

    const [slow2Res, slow3Res] = await Promise.all([slow2Promise, slow3Promise]);
    assert.equal(slow2Res.status, 200);
    assert.equal(slow3Res.status, 200);
    assert.equal(slow2Res.json.result.structuredContent.cancelled, true);
    assert.equal(slow3Res.json.result.structuredContent.cancelled, true);
  } finally {
    await bridge.close('test_done');
    rmTempDir(tmpDir);
  }
});

test('idle reaper, prewarm default retention, crash recovery, cold-start retry and retry cancellation', async () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'se-bridge-life-'));
  const fakeChild = writeFakeChild(tmpDir);
  const failOnceMarker = path.join(tmpDir, 'fail-once.flag');

  const { bridge, baseUrl } = await startBridge({
    seBin: process.execPath,
    seArgs: [fakeChild],
    maxSessions: 4,
    idleTtlMs: 1_000,
    reaperIntervalMs: 250,
    shutdownGraceMs: 1_000,
    coldStartRetryDelayMs: 50,
    prewarmDefault: true,
    childEnv: { ...process.env, FAKE_FAIL_ONCE_MARKER: failOnceMarker },
  });

  try {
    // Wait for prewarm default to finish (even after 1st startup exit -> cold-start retry succeeds).
    const defResp = await postMcp(baseUrl, { jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'whoami' } });
    assert.equal(defResp.status, 200);
    assert.ok(fs.existsSync(failOnceMarker), 'first startup should have triggered cold-start retry');

    // Open explicit session, then verify idle reaper reaps explicit session while keeping prewarmed __default__.
    const exp = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: 2, method: 'tools/call', params: { name: 'whoami' } },
      { 'X-CH-Agent-Session-Id': 'ephemeral-1' },
    );
    assert.equal(exp.status, 200);
    assert.equal(bridge.pool.sessions.has('ch:ephemeral-1'), true);

    await new Promise((resolve) => setTimeout(resolve, 1_500));
    assert.equal(bridge.pool.sessions.has('ch:ephemeral-1'), false);
    assert.equal(bridge.pool.sessions.has('__default__'), true);

    const healthRes = await fetch(`${baseUrl}/health`);
    const health = await healthRes.json();
    assert.equal(health.ok, true);
    assert.equal(health.childRunning, true);

    // Child crash fails in-flight call immediately, next call spawns fresh child & preserves clientInfo (Tor 2 B-03).
    const initCrash = await postMcp(
      baseUrl,
      {
        jsonrpc: '2.0',
        id: 30,
        method: 'initialize',
        params: { protocolVersion: '2025-06-18', clientInfo: { name: 'claude-code', version: '2.1' } },
      },
      { 'X-CH-Agent-Session-Id': 'crash-sess' },
    );
    assert.equal(initCrash.status, 200);
    const beforeCrash = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: 3, method: 'tools/call', params: { name: 'whoami' } },
      { 'X-CH-Agent-Session-Id': 'crash-sess' },
    );
    const oldPid = beforeCrash.json.result.structuredContent.pid;
    assert.equal(beforeCrash.json.result.structuredContent.clientInfo.name, 'claude-code');
    const crashed = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: 4, method: 'tools/call', params: { name: 'crash' } },
      { 'X-CH-Agent-Session-Id': 'crash-sess' },
    );
    assert.equal(crashed.status, 500);
    const recovered = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: 5, method: 'tools/call', params: { name: 'whoami' } },
      { 'X-CH-Agent-Session-Id': 'crash-sess' },
    );
    assert.equal(recovered.status, 200);
    assert.notEqual(recovered.json.result.structuredContent.pid, oldPid);
    assert.equal(recovered.json.result.structuredContent.clientInfo.name, 'claude-code');
  } finally {
    await bridge.close('test_done');
  }

  // Concurrent caller during cold-start retry delay must share the single retry (Tor 2 B-01).
  const raceFailMarker = path.join(tmpDir, 'race-fail-once.flag');
  const raceSpawnLog = path.join(tmpDir, 'race-spawns.log');
  const raceBridge = await startBridge({
    seBin: process.execPath,
    seArgs: [fakeChild],
    maxSessions: 4,
    coldStartRetryDelayMs: 400,
    shutdownGraceMs: 500,
    childEnv: {
      ...process.env,
      FAKE_FAIL_ONCE_MARKER: raceFailMarker,
      FAKE_SPAWN_LOG: raceSpawnLog,
    },
  });
  try {
    const req1 = postMcp(
      raceBridge.baseUrl,
      { jsonrpc: '2.0', id: 'race-1', method: 'tools/call', params: { name: 'whoami' } },
      { 'X-CH-Agent-Session-Id': 'retry-race-sess' },
    );
    await waitForSpawnCount(raceSpawnLog, 1);
    await new Promise((resolve) => setTimeout(resolve, 60));
    const req2 = postMcp(
      raceBridge.baseUrl,
      { jsonrpc: '2.0', id: 'race-2', method: 'tools/call', params: { name: 'whoami' } },
      { 'X-CH-Agent-Session-Id': 'retry-race-sess' },
    );
    const [res1, res2] = await Promise.all([req1, req2]);
    assert.equal(res1.status, 200);
    assert.equal(res2.status, 200);
    assert.equal(
      res1.json.result.structuredContent.pid,
      res2.json.result.structuredContent.pid,
      'Concurrent callers during cold-start retry must land on the exact same child PID',
    );
    assert.equal(readSpawnCount(raceSpawnLog), 2, 'Expected exactly 1 failed attempt + 1 deduplicated retry');
  } finally {
    await raceBridge.bridge.close('test_done');
  }

  // Shutdown during cold-start retry delay must cancel retry and never spawn a second child (Tor 1 A-04 / Tor 2 B-02).
  const abortSpawnLog = path.join(tmpDir, 'abort-spawns.log');
  const retryBridge = await startBridge({
    seBin: process.execPath,
    seArgs: [fakeChild],
    maxSessions: 2,
    coldStartRetryDelayMs: 500,
    shutdownGraceMs: 500,
    childEnv: {
      ...process.env,
      FAKE_ALWAYS_FAIL_INIT: '1',
      FAKE_SPAWN_LOG: abortSpawnLog,
    },
  });
  try {
    const startReq = postMcp(
      retryBridge.baseUrl,
      { jsonrpc: '2.0', id: 1, method: 'ping' },
      { 'X-CH-Agent-Session-Id': 'retry-abort' },
    );
    await waitForSpawnCount(abortSpawnLog, 1);
    await new Promise((resolve) => setTimeout(resolve, 60));
    const delPromise = deleteMcp(retryBridge.baseUrl, { 'X-CH-Agent-Session-Id': 'retry-abort' });
    const [reqOut, delOut] = await Promise.all([startReq, delPromise]);
    assert.equal(delOut.status, 204);
    assert.equal(reqOut.status, 500);
    await new Promise((resolve) => setTimeout(resolve, 550));
    assert.equal(readSpawnCount(abortSpawnLog), 1, 'Aborted cold-start retry must never spawn a second child');
  } finally {
    await retryBridge.bridge.close('test_done');
    rmTempDir(tmpDir);
  }
});

test('HTTP security controls, status codes, JSON-RPC id=0 / batch and env config parsing', async () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'se-bridge-http-'));
  const fakeChild = writeFakeChild(tmpDir);
  const { bridge, baseUrl } = await startBridge({
    seBin: process.execPath,
    seArgs: [fakeChild],
    maxSessions: 4,
    shutdownGraceMs: 1_000,
  });

  try {
    // 404 unknown route
    const notFound = await fetch(`${baseUrl}/other`);
    assert.equal(notFound.status, 404);

    // 403 browser Origin header forbidden
    const originForbidden = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: 1, method: 'ping' },
      { Origin: 'https://evil.example' },
    );
    assert.equal(originForbidden.status, 403);

    // 401 unauthorized
    const unauth = await fetch(`${baseUrl}/mcp`, {
      method: 'POST',
      headers: { Authorization: 'Bearer wrong-token', 'Content-Type': 'application/json' },
      body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'ping' }),
    });
    assert.equal(unauth.status, 401);

    // 405 method not allowed
    const badMethod = await fetch(`${baseUrl}/mcp`, {
      method: 'GET',
      headers: { Authorization: `Bearer ${TEST_TOKEN}` },
    });
    assert.equal(badMethod.status, 405);
    assert.equal(badMethod.headers.get('allow'), 'POST, DELETE');

    // 400 JSON parse error
    const badJson = await postMcp(baseUrl, '{not-json');
    assert.equal(badJson.status, 400);
    assert.equal(badJson.json.error.code, -32700);

    // 400 invalid id=null without allocating a session or starting any child
    const nullId = await postMcp(
      baseUrl,
      { jsonrpc: '2.0', id: null, method: 'ping' },
      { 'X-CH-Agent-Session-Id': 'invalid-id-sess' },
    );
    assert.equal(nullId.status, 400);
    assert.equal(nullId.json.error.code, -32600);
    assert.equal(bridge.pool.stats().activeSessions, 0);
    assert.equal(bridge.pool.stats().runningChildren, 0);

    // Valid batch with id: 0 and id: "" plus notification
    const batch = await postMcp(
      baseUrl,
      [
        { jsonrpc: '2.0', id: 0, method: 'ping' },
        { jsonrpc: '2.0', id: '', method: 'tools/list', params: {} },
        { jsonrpc: '2.0', method: 'notifications/initialized' },
      ],
      { 'X-CH-Agent-Session-Id': 'batch-sess' },
    );
    assert.equal(batch.status, 200);
    assert.equal(batch.json.length, 2);
    assert.equal(batch.json[0].id, 0);
    assert.equal(batch.json[1].id, '');

    // 413 Payload Too Large (> 8 MiB) over raw chunked http.request (safe on Linux and Windows TCP)
    const status413 = await new Promise((resolve, reject) => {
      const url = new URL(`${baseUrl}/mcp`);
      let settled = false;
      let stopWriting = false;
      let lastErr = null;
      const timer = setTimeout(() => {
        if (settled) return;
        settled = true;
        stopWriting = true;
        req.destroy();
        reject(new Error('413 request timed out without response'));
      }, 15_000);
      timer.unref?.();
      const finishOk = (code) => {
        if (settled) return;
        settled = true;
        stopWriting = true;
        clearTimeout(timer);
        resolve(code);
      };
      const finishErr = (err) => {
        if (settled) return;
        settled = true;
        stopWriting = true;
        clearTimeout(timer);
        reject(err);
      };
      const req = http.request(
        {
          hostname: url.hostname,
          port: url.port,
          path: url.pathname,
          method: 'POST',
          headers: {
            Authorization: `Bearer ${TEST_TOKEN}`,
            'Content-Type': 'application/json',
          },
        },
        (res) => {
          stopWriting = true;
          const resChunks = [];
          res.on('data', (d) => resChunks.push(d));
          res.on('end', () => {
            const text = Buffer.concat(resChunks).toString('utf8');
            req.destroy();
            finishOk({ status: res.statusCode, text });
          });
        },
      );
      req.on('error', (err) => {
        stopWriting = true;
        lastErr = err;
      });
      req.on('close', () => {
        if (!settled) {
          finishErr(lastErr || new Error('413 request closed before receiving HTTP response'));
        }
      });
      const chunk = Buffer.alloc(1024 * 1024, 0x61);
      let written = 0;
      const pump = () => {
        while (!stopWriting && !req.destroyed && written < 9) {
          written += 1;
          if (!req.write(chunk)) {
            req.once('drain', pump);
            return;
          }
        }
        if (!stopWriting && !req.destroyed) {
          req.end();
        }
      };
      pump();
    });
    assert.equal(status413.status, 413);
    assert.equal(JSON.parse(status413.text).error, 'Payload Too Large');

    // Env config defaults & overrides
    const defaults = loadConfigFromEnv({});
    assert.equal(defaults.listenHost, '127.0.0.1');
    assert.equal(defaults.listenPort, 19879);
    assert.equal(defaults.seBin, 'se');
    assert.equal(defaults.maxSessions, 16);
    assert.equal(defaults.idleTtlMs, 1_800_000);
    assert.equal(defaults.shutdownGraceMs, 15_000);
    assert.equal(defaults.prewarmDefault, true);
    assert.ok(defaults.tokenFile.endsWith(path.join('mcp-http-bridge', 'mcp.token')));

    const custom = loadConfigFromEnv({
      MCP_MAX_SESSIONS: '999',
      MCP_SHUTDOWN_GRACE_MS: '8000',
      MCP_PREWARM_DEFAULT: 'false',
    });
    assert.equal(custom.maxSessions, 64);
    assert.equal(custom.shutdownGraceMs, 8_000);
    assert.equal(custom.prewarmDefault, false);
  } finally {
    await bridge.close('test_done');
    rmTempDir(tmpDir);
  }
});

function memoryPool(maxSessions) {
  return new SessionPool({
    maxSessions, idleTtlMs: 1000, now: () => 0,
    childFactory: ({ sessionLabel }) => ({
      ensureStarted: async () => {},
      isRunning: () => true,
      pendingCount: 0,
      shutdown: async () => {},
      handleRpc: async ({ params }) => ({
        result: { structuredContent: params?.name === 'copy'
          ? { job_id: 'j1', status: 'running' }
          : params?.name === 'job_status'
            ? { jobs: [{ job_id: 'j1', status: 'running' }] }
            : { sessionLabel } },
      }),
    }),
  });
}

test('gateway echo and DELETE bind the same child without aliasing a direct MCP name', async t => {
  const pool = memoryPool(2);
  t.after(() => pool.shutdownAll());
  const ping = { id: 1, method: 'ping' };
  const gateway = { 'x-hub-gateway-session': 'g' };
  const first = await pool.execute(gateway, ping);
  const echo = { 'mcp-session-id': first.responseSessionId };
  const direct = await pool.execute({ 'mcp-session-id': 'g' }, ping);
  assert.notDeepEqual(first.body, direct.body);
  assert.deepEqual(await pool.execute(echo, ping), first);
  assert.deepEqual(await pool.execute({ ...gateway, ...echo }, ping), first);
  assert.equal((await pool.deleteSession(echo)).deleted, true);
  assert.deepEqual([...pool.sessions.keys()], ['mcp:g']);
});

test('LRU and idle reaping retain background jobs, recheck completion and prefer prewarm', async t => {
  const pool = memoryPool(2);
  t.after(() => pool.shutdownAll());
  pool.prewarmDefaultSession();
  const copy = { id: 1, method: 'tools/call', params: { name: 'copy', arguments: { wait_seconds: 0 } } };
  const call = (id, msg = copy) => pool.execute({ 'mcp-session-id': id }, msg);
  await call('a', [copy]);
  await call('b');
  assert.equal(pool.sessions.has('__default__'), false);
  await assert.rejects(call('c'), PoolCapacityError);
  const a = pool.sessions.get('mcp:a');
  await a.probe;
  pool.reapIdle(2000);
  assert.equal(pool.sessions.size, 2);
  await a.probe;
  a.child.handleRpc = async () => ({ result: { structuredContent: { jobs: [] } } });
  pool.reapIdle(2000);
  await a.probe;
  pool.reapIdle(2000);
  assert.deepEqual([...pool.sessions.keys()], ['mcp:b']);
});

test('timeout cancels internal RPC id and retains pending grace without replay', async t => {
  const child = new StdioMcpChild();
  const sent = [];
  child.isRunning = () => true;
  child.proc = { stdin: { writable: true, write(line) { sent.push(JSON.parse(line)); } } };
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const result = child._rawCall('tools/call', {}, 'caller', 40);
  t.mock.timers.tick(40);
  await assert.rejects(result, /timed out.*outcome unknown/);
  assert.equal(sent.length, 2);
  assert.equal(sent[1].method, 'notifications/cancelled');
  assert.equal(sent[1].params.requestId, sent[0].id);
  assert.equal(child.pendingCount, 1);
  t.mock.timers.tick(2000);
  assert.equal(child.pendingCount, 0);
});
