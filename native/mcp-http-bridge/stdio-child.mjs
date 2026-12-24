import { spawn } from 'node:child_process';
import readline from 'node:readline';

const DEFAULT_CLIENT_INFO = Object.freeze({
  name: 'smart-explorer-http-bridge',
  version: '2.0.0',
});
const SUPPORTED_PROTOCOL_VERSIONS = new Set([
  '2024-11-05',
  '2025-03-26',
  '2025-06-18',
  '2025-11-25',
]);
const INTERNAL_PROTOCOL_VERSION = '2025-03-26';

export function isValidJsonRpcId(value) {
  return typeof value === 'string' || (typeof value === 'number' && Number.isFinite(value));
}

export function sanitizeClientInfo(raw) {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return null;
  if (typeof raw.name !== 'string') return null;
  const name = raw.name.trim();
  if (!name || name.length > 128) return null;
  const rawVersion = typeof raw.version === 'string' ? raw.version.trim() : '';
  const version = rawVersion && rawVersion.length <= 64 ? rawVersion : '0.0.0';
  return { name, version };
}

function killProcessTree(proc, signal) {
  if (!proc || proc.exitCode !== null || proc.signalCode !== null) return;
  if (process.platform !== 'win32' && typeof proc.pid === 'number' && proc.pid > 0) {
    try {
      process.kill(-proc.pid, signal);
      return;
    } catch (err) {
      if (err && err.code === 'ESRCH') return;
    }
  }
  try {
    proc.kill(signal);
  } catch (err) {
    if (!err || err.code !== 'ESRCH') {
      // Best-effort process cleanup
    }
  }
}

export class StdioMcpChild {
  constructor(options = {}) {
    this.seBin = options.seBin || 'se';
    this.seArgs = Array.isArray(options.seArgs) ? [...options.seArgs] : ['mcp'];
    this.sessionLabel = options.sessionLabel || 'default';
    this.requestTimeoutMs = options.requestTimeoutMs ?? 180_000;
    this.shutdownGraceMs = options.shutdownGraceMs ?? 15_000;
    this.coldStartRetryDelayMs = options.coldStartRetryDelayMs ?? 75;
    this.childEnv = options.childEnv || null;
    this.preserveXdg = options.preserveXdg === true;
    this.clientInfo = sanitizeClientInfo(options.clientInfo) || null;
    this.logger = options.logger || console;

    this.proc = null;
    this.rl = null;
    this.nextId = 1;
    this.pending = new Map();
    this.starting = false;
    this.initPromise = null;
    this.initResult = null;
    this.hasStartedOnce = false;
    this.closing = false;
    this.shutdownPromise = null;
    this.retryTimer = null;
    this.cancelRetry = null;
  }

  get pendingCount() {
    return this.pending.size;
  }

  isRunning() {
    return Boolean(
      this.proc && !this.proc.killed && this.proc.exitCode === null && this.proc.signalCode === null,
    );
  }

  ensureStarted(clientInfoOverride = null) {
    if (this.closing) {
      return Promise.reject(new Error('smart-explorer session is closing'));
    }
    const parsedInfo = sanitizeClientInfo(clientInfoOverride);
    if (parsedInfo) {
      this.clientInfo = parsedInfo;
    }
    if ((this.starting || this.isRunning()) && this.initPromise) {
      return this.initPromise;
    }
    this.starting = true;
    const p = this._startAndInitWithRetry().then(
      (result) => {
        if (this.initPromise === p) {
          this.starting = false;
          if (!this.isRunning()) {
            this.initPromise = null;
          }
        }
        return result;
      },
      (err) => {
        if (this.initPromise === p) {
          this.starting = false;
          this.initPromise = null;
        }
        throw err;
      },
    );
    this.initPromise = p;
    return p;
  }

  async _startAndInitWithRetry() {
    try {
      return await this._spawnAndInit();
    } catch (firstErr) {
      if (this.closing || this.initResult !== null) {
        throw firstErr;
      }
      await this._waitRetryDelay(this.coldStartRetryDelayMs);
      if (this.closing) {
        throw new Error('smart-explorer session is closing');
      }
      return await this._spawnAndInit();
    }
  }

  _waitRetryDelay(delayMs) {
    return new Promise((resolve, reject) => {
      if (this.closing) {
        reject(new Error('smart-explorer session is closing'));
        return;
      }
      const timer = setTimeout(() => {
        this.retryTimer = null;
        this.cancelRetry = null;
        resolve();
      }, delayMs);
      timer.unref?.();
      this.retryTimer = timer;
      this.cancelRetry = () => {
        clearTimeout(timer);
        this.retryTimer = null;
        this.cancelRetry = null;
        reject(new Error('smart-explorer session is closing'));
      };
    });
  }

  _buildChildEnv() {
    const env = { ...(this.childEnv || process.env) };
    delete env.SMART_EXPLORER_MCP_TOKEN;
    delete env.SMART_EXPLORER_MCP_TOKEN_FILE;
    if (!this.preserveXdg) {
      delete env.XDG_CONFIG_HOME;
      delete env.XDG_DATA_HOME;
      delete env.XDG_STATE_HOME;
    }
    return env;
  }

  async _spawnAndInit() {
    if (this.closing) {
      throw new Error('smart-explorer session is closing');
    }
    const proc = spawn(this.seBin, this.seArgs, {
      stdio: ['pipe', 'pipe', 'pipe'],
      env: this._buildChildEnv(),
      detached: process.platform !== 'win32',
    });
    if (this.closing) {
      killProcessTree(proc, 'SIGTERM');
      throw new Error('smart-explorer session is closing');
    }
    this.proc = proc;

    proc.stdin.on('error', (err) => {
      if (!this.closing && err && err.code !== 'EPIPE') {
        this.logger.error(`[bridge:${this.sessionLabel}] stdin error:`, err.message);
      }
    });

    proc.stderr.on('data', (chunk) => {
      const text = chunk.toString('utf8').trim();
      if (text) this.logger.error(`[smart-explorer-mcp:${this.sessionLabel}]`, text);
    });

    const rl = readline.createInterface({ input: proc.stdout, crlfDelay: Infinity });
    this.rl = rl;
    rl.on('line', (line) => {
      if (this.proc !== proc) return;
      const trimmed = line.trim();
      if (!trimmed) return;
      let msg;
      try {
        msg = JSON.parse(trimmed);
      } catch {
        return;
      }
      if (msg && Object.prototype.hasOwnProperty.call(msg, 'id') && msg.id !== null) {
        const entry = this.pending.get(msg.id);
        if (entry) {
          this.pending.delete(msg.id);
          clearTimeout(entry.timer);
          entry.resolve(msg);
        }
      }
    });

    let finalized = false;
    const finalize = (reasonText) => {
      if (finalized) return;
      finalized = true;
      rl.close();
      proc.stdin?.destroy();
      proc.stdout?.destroy();
      proc.stderr?.destroy();
      if (this.proc === proc) {
        this.logger.error(`[bridge:${this.sessionLabel}] ${reasonText}`);
        for (const [, entry] of this.pending.entries()) {
          clearTimeout(entry.timer);
          entry.reject(new Error(reasonText));
        }
        this.pending.clear();
        this.proc = null;
        this.rl = null;
        if (!this.starting) {
          this.initPromise = null;
        }
        this.initResult = null;
      }
    };

    proc.on('close', (code, signal) => {
      finalize(`smart-explorer exited (code=${code}, signal=${signal})`);
    });
    proc.on('error', (err) => {
      finalize(`smart-explorer spawn error: ${err.message}`);
    });

    const clientInfo = this.clientInfo || DEFAULT_CLIENT_INFO;
    const detachFailedInit = () => {
      rl.close();
      proc.stdin?.destroy();
      proc.stdout?.destroy();
      proc.stderr?.destroy();
      if (this.proc === proc) {
        this.proc = null;
        this.rl = null;
        if (!this.starting) {
          this.initPromise = null;
        }
        this.initResult = null;
      }
      killProcessTree(proc, 'SIGTERM');
    };
    let initResp;
    try {
      initResp = await this._rawCall(
        'initialize',
        {
          protocolVersion: INTERNAL_PROTOCOL_VERSION,
          capabilities: {},
          clientInfo,
        },
        undefined,
      );
    } catch (err) {
      detachFailedInit();
      throw err;
    }
    if (initResp.error) {
      detachFailedInit();
      throw new Error(`initialize failed: ${JSON.stringify(initResp.error)}`);
    }
    this.initResult = initResp.result;
    this.hasStartedOnce = true;
    this._rawNotify('notifications/initialized', {});
    return this.initResult;
  }

  _rawNotify(method, params) {
    if (!this.isRunning() || !this.proc.stdin || this.proc.stdin.destroyed || !this.proc.stdin.writable) {
      return;
    }
    const payload = params === undefined
      ? { jsonrpc: '2.0', method }
      : { jsonrpc: '2.0', method, params };
    try {
      this.proc.stdin.write(`${JSON.stringify(payload)}\n`);
    } catch {
      // Handled via stdin error / close lifecycle
    }
  }

  _rawCall(method, params, clientId, timeoutMs = this.requestTimeoutMs) {
    return new Promise((resolve, reject) => {
      if (!this.isRunning() || !this.proc.stdin || this.proc.stdin.destroyed || !this.proc.stdin.writable) {
        reject(new Error('smart-explorer child is not running'));
        return;
      }
      const internalId = this.nextId++;
      const timer = setTimeout(() => {
        const entry = this.pending.get(internalId);
        if (!entry) return;
        // An expired initialize tears down its process; it cannot be cancelled.
        if (method === 'initialize') {
          this.pending.delete(internalId);
        } else {
          this._rawNotify('notifications/cancelled', {
            requestId: internalId, reason: 'HTTP bridge request timeout',
          });
          // Count the retiring RPC until its reply or the bounded grace.
          entry.clientId = undefined;
          entry.timer = setTimeout(() => this.pending.delete(internalId), 2000);
          entry.timer.unref?.();
        }
        const error = new Error('MCP call "' + method + '" timed out after ' + timeoutMs + 'ms; outcome unknown, not retried');
        error.code = 'MCP_TIMEOUT';
        reject(error);
      }, timeoutMs);
      timer.unref?.();
      this.pending.set(internalId, { resolve, reject, timer, clientId });
      const payload = params === undefined
        ? { jsonrpc: '2.0', id: internalId, method }
        : { jsonrpc: '2.0', id: internalId, method, params };
      try {
        this.proc.stdin.write(`${JSON.stringify(payload)}\n`, (err) => {
          if (err) {
            const entry = this.pending.get(internalId);
            if (entry) {
              this.pending.delete(internalId);
              clearTimeout(entry.timer);
              entry.reject(new Error(`stdin write failed for "${method}": ${err.message}`));
            }
          }
        });
      } catch (err) {
        const entry = this.pending.get(internalId);
        if (entry) {
          this.pending.delete(internalId);
          clearTimeout(entry.timer);
        }
        reject(new Error(`stdin write failed for "${method}": ${err instanceof Error ? err.message : String(err)}`));
      }
    });
  }

  async handleRpc(msg, timeoutMs = this.requestTimeoutMs) {
    if (!msg || typeof msg !== 'object' || Array.isArray(msg)) {
      return {
        jsonrpc: '2.0',
        id: null,
        error: { code: -32600, message: 'Invalid JSON-RPC request' },
      };
    }
    const hasId = Object.prototype.hasOwnProperty.call(msg, 'id') && msg.id !== undefined;
    if (hasId && !isValidJsonRpcId(msg.id)) {
      return {
        jsonrpc: '2.0',
        id: null,
        error: { code: -32600, message: 'Invalid JSON-RPC request id' },
      };
    }
    const method = msg.method;
    if (typeof method !== 'string' || method.length === 0) {
      return {
        jsonrpc: '2.0',
        id: hasId ? msg.id : null,
        error: { code: -32600, message: 'Invalid JSON-RPC method' },
      };
    }

    if (!hasId) {
      if (method === 'notifications/initialized') {
        return null;
      }
      if (method === 'notifications/cancelled') {
        const clientReqId = msg.params?.requestId;
        if (this.isRunning() && isValidJsonRpcId(clientReqId)) {
          for (const [internalId, entry] of this.pending.entries()) {
            if (entry.clientId === clientReqId) {
              this._rawNotify(method, { ...msg.params, requestId: internalId });
            }
          }
        }
        return null;
      }
      if (this.isRunning()) {
        this._rawNotify(method, msg.params);
      }
      return null;
    }

    if (method === 'initialize') {
      const initResult = await this.ensureStarted(msg.params?.clientInfo);
      const requestedVersion = msg.params?.protocolVersion;
      const protocolVersion = SUPPORTED_PROTOCOL_VERSIONS.has(requestedVersion)
        ? requestedVersion
        : (initResult?.protocolVersion || INTERNAL_PROTOCOL_VERSION);
      return {
        jsonrpc: '2.0',
        id: msg.id,
        result: {
          ...initResult,
          protocolVersion,
        },
      };
    }

    await this.ensureStarted();

    if (method === 'ping') {
      return { jsonrpc: '2.0', id: msg.id, result: {} };
    }

    const resp = await this._rawCall(method, msg.params, msg.id, timeoutMs);
    return { ...resp, jsonrpc: '2.0', id: msg.id };
  }

  shutdown(reason = 'shutdown') {
    if (this.shutdownPromise) {
      return this.shutdownPromise;
    }
    this.closing = true;
    this.starting = false;
    if (this.cancelRetry) {
      this.cancelRetry();
    }
    for (const [, entry] of this.pending.entries()) {
      clearTimeout(entry.timer);
      entry.reject(new Error(`smart-explorer session closed (${reason})`));
    }
    this.pending.clear();

    const proc = this.proc;
    const rl = this.rl;
    if (!proc || proc.exitCode !== null || proc.signalCode !== null) {
      rl?.close();
      this.proc = null;
      this.rl = null;
      this.initPromise = null;
      this.initResult = null;
      this.shutdownPromise = Promise.resolve();
      return this.shutdownPromise;
    }

    this.shutdownPromise = new Promise((resolve) => {
      let settled = false;
      const termDelayMs = Math.max(200, this.shutdownGraceMs);
      const killDelayMs = termDelayMs + Math.min(termDelayMs, 5_000);
      const hardCapMs = killDelayMs + 1_000;

      const done = () => {
        if (settled) return;
        settled = true;
        clearTimeout(termTimer);
        clearTimeout(killTimer);
        clearTimeout(capTimer);
        rl?.close();
        proc.stdin?.destroy();
        proc.stdout?.destroy();
        proc.stderr?.destroy();
        proc.unref?.();
        if (this.proc === proc) {
          this.proc = null;
          this.rl = null;
          this.initPromise = null;
          this.initResult = null;
        }
        resolve();
      };

      const termTimer = setTimeout(() => killProcessTree(proc, 'SIGTERM'), termDelayMs);
      const killTimer = setTimeout(() => killProcessTree(proc, 'SIGKILL'), killDelayMs);
      const capTimer = setTimeout(done, hardCapMs);
      termTimer.unref?.();
      killTimer.unref?.();
      capTimer.unref?.();

      proc.once('close', done);
      proc.once('exit', done);

      try {
        if (proc.stdin && !proc.stdin.destroyed) {
          proc.stdin.end();
        }
      } catch {
        killProcessTree(proc, 'SIGTERM');
      }
    });

    return this.shutdownPromise;
  }
}
