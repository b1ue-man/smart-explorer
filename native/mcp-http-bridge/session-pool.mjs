import crypto from 'node:crypto';
import { isValidJsonRpcId, StdioMcpChild } from './stdio-child.mjs';

const VALID_SESSION_PART = /^[\x21-\x2b\x2d-\x7e]{1,128}$/;

export class InvalidSessionHeaderError extends Error {
  constructor(message) {
    super(message);
    this.name = 'InvalidSessionHeaderError';
  }
}

export class InvalidJsonRpcEnvelopeError extends Error {
  constructor(message) {
    super(message);
    this.name = 'InvalidJsonRpcEnvelopeError';
  }
}

export class PoolCapacityError extends Error {
  constructor(maxSessions) {
    super(`MCP session pool capacity reached (${maxSessions} active sessions); retry shortly`);
    this.name = 'PoolCapacityError';
    this.maxSessions = maxSessions;
  }
}

export function validateSessionHeaderValue(raw, headerName) {
  if (raw === undefined || raw === null) return null;
  const rawItems = Array.isArray(raw) ? raw : [raw];
  const parts = [];
  for (const item of rawItems) {
    if (typeof item !== 'string') {
      throw new InvalidSessionHeaderError(`Invalid ${headerName} header`);
    }
    for (const segment of item.split(',')) {
      const trimmed = segment.trim();
      if (!trimmed || !VALID_SESSION_PART.test(trimmed)) {
        throw new InvalidSessionHeaderError(`Invalid ${headerName} header`);
      }
      parts.push(trimmed);
    }
  }
  if (parts.length === 0) {
    throw new InvalidSessionHeaderError(`Invalid ${headerName} header`);
  }
  const unique = new Set(parts);
  if (unique.size > 1) {
    throw new InvalidSessionHeaderError(`Conflicting duplicate ${headerName} header values`);
  }
  return parts[0];
}

export function validateTopLevelEnvelope(parsedBody) {
  if (Array.isArray(parsedBody)) {
    if (parsedBody.length === 0) {
      throw new InvalidJsonRpcEnvelopeError('Empty JSON-RPC batch');
    }
    return { isBatch: true, items: parsedBody };
  }
  if (parsedBody && typeof parsedBody === 'object') {
    const hasId = Object.prototype.hasOwnProperty.call(parsedBody, 'id') && parsedBody.id !== undefined;
    if (hasId && !isValidJsonRpcId(parsedBody.id)) {
      throw new InvalidJsonRpcEnvelopeError('Invalid JSON-RPC request id');
    }
    if (typeof parsedBody.method !== 'string' || parsedBody.method.length === 0) {
      throw new InvalidJsonRpcEnvelopeError('Invalid JSON-RPC method');
    }
    return { isBatch: false, items: [parsedBody] };
  }
  throw new InvalidJsonRpcEnvelopeError('Invalid JSON-RPC request');
}

function readHeader(headers, name) {
  if (!headers || typeof headers !== 'object') return undefined;
  return headers[name];
}

export class SessionPool {
  constructor(options = {}) {
    this.seBin = options.seBin || 'se';
    this.seArgs = Array.isArray(options.seArgs) ? [...options.seArgs] : ['mcp'];
    this.maxSessions = Math.min(64, Math.max(1, options.maxSessions ?? 16));
    this.idleTtlMs = Math.max(1_000, options.idleTtlMs ?? 1_800_000);
    this.reaperIntervalMs = Math.max(250, options.reaperIntervalMs ?? 60_000);
    this.requestTimeoutMs = Math.max(1_000, options.requestTimeoutMs ?? 180_000);
    this.shutdownGraceMs = Math.max(200, options.shutdownGraceMs ?? 15_000);
    this.coldStartRetryDelayMs = options.coldStartRetryDelayMs ?? 75;
    this.prewarmDefault = options.prewarmDefault !== false;
    this.childEnv = options.childEnv || null;
    this.preserveXdg = options.preserveXdg === true;
    this.logger = options.logger || console;
    this.now = options.now || (() => Date.now());
    this.childFactory = options.childFactory || ((childOpts) => new StdioMcpChild(childOpts));

    this.defaultSessionId = crypto.randomUUID();
    this.sessions = new Map();
    this.draining = new Map();
    this.closed = false;

    this.reaperTimer = setInterval(() => {
      this.reapIdle();
    }, this.reaperIntervalMs);
    this.reaperTimer.unref?.();
  }

  _createChild(label) {
    return this.childFactory({
      seBin: this.seBin,
      seArgs: this.seArgs,
      sessionLabel: label,
      requestTimeoutMs: this.requestTimeoutMs,
      shutdownGraceMs: this.shutdownGraceMs,
      coldStartRetryDelayMs: this.coldStartRetryDelayMs,
      childEnv: this.childEnv,
      preserveXdg: this.preserveXdg,
      logger: this.logger,
    });
  }

  _trackDrain(child, reason) {
    const existing = this.draining.get(child);
    if (existing) return existing;
    const promise = Promise.resolve()
      .then(() => child.shutdown(reason))
      .catch(() => {})
      .finally(() => {
        this.draining.delete(child);
      });
    this.draining.set(child, promise);
    return promise;
  }

  resolveSessionTarget(headers, items = [], allowMint = true) {
    const chId = validateSessionHeaderValue(
      readHeader(headers, 'x-ch-agent-session-id'),
      'X-CH-Agent-Session-Id',
    );
    const mcpId = validateSessionHeaderValue(
      readHeader(headers, 'mcp-session-id'),
      'Mcp-Session-Id',
    );
    const gwId = validateSessionHeaderValue(
      readHeader(headers, 'x-hub-gateway-session'),
      'X-Hub-Gateway-Session',
    );

    if (chId) {
      return { poolKey: `ch:${chId}`, responseSessionId: chId, explicit: true };
    }
    if (mcpId) {
      // Only a minted, live gateway alias can select a gateway entry. A
      // caller-supplied MCP id equal to a gateway name stays independent.
      for (const entry of this.sessions.values()) {
        if (entry.poolKey.startsWith('gw:') && entry.responseSessionId === mcpId) {
          return { poolKey: entry.poolKey, responseSessionId: mcpId, explicit: true };
        }
      }
      if (mcpId === this.defaultSessionId) {
        return { poolKey: '__default__', responseSessionId: this.defaultSessionId, explicit: false };
      }
      return { poolKey: `mcp:${mcpId}`, responseSessionId: mcpId, explicit: true };
    }
    if (gwId) {
      const poolKey = 'gw:' + gwId;
      const responseSessionId = this.sessions.get(poolKey)?.responseSessionId ?? crypto.randomUUID();
      return { poolKey, responseSessionId, explicit: true };
    }
    const hasInitialize = allowMint && items.some(
      (item) => item && typeof item === 'object' && !Array.isArray(item) && item.method === 'initialize',
    );
    if (hasInitialize) {
      const minted = crypto.randomUUID();
      return { poolKey: `mcp:${minted}`, responseSessionId: minted, explicit: true, minted: true };
    }
    return { poolKey: '__default__', responseSessionId: this.defaultSessionId, explicit: false };
  }

  _acquireEntry(target) {
    const now = this.now();
    const existing = this.sessions.get(target.poolKey);
    if (existing) {
      existing.inFlight += 1;
      existing.onlyPrewarmed = false;
      existing.lastUsedAt = now;
      return existing;
    }

    if (this.sessions.size >= this.maxSessions) {
      this.reapIdle(now);
    }

    if (this.sessions.size >= this.maxSessions) {
      const victimKey = this._pickLruIdleKey();
      if (!victimKey) {
        throw new PoolCapacityError(this.maxSessions);
      }
      const victim = this.sessions.get(victimKey);
      this.sessions.delete(victimKey);
      this._trackDrain(victim.child, 'lru_evicted');
    }

    const entry = {
      poolKey: target.poolKey,
      responseSessionId: target.responseSessionId,
      child: this._createChild(target.poolKey),
      createdAt: now,
      lastUsedAt: now,
      inFlight: 1,
      activeJobs: new Set(),
    };
    this.sessions.set(target.poolKey, entry);
    return entry;
  }

  async _rpc(entry, item) {
    try {
      const out = await entry.child.handleRpc(item);
      const data = out?.result?.structuredContent;
      const jobs = Array.isArray(data?.jobs) ? data.jobs : [data];
      for (const job of jobs) {
        if (typeof job?.job_id !== 'string') continue;
        if (job.status === 'running') entry.activeJobs.add(job.job_id);
        else if (job.status) entry.activeJobs.delete(job.job_id);
      }
      return out;
    } catch (error) {
      // A late start reply can be lost when the HTTP caller times out.
      if (error?.code === 'MCP_TIMEOUT' && item?.method === 'tools/call') {
        entry.activeJobs.add(null);
      }
      throw error;
    } finally {
      entry.revision = (entry.revision ?? 0) + 1;
    }
  }

  _busy(entry) {
    if (entry.inFlight || entry.child.pendingCount || entry.probe) return true;
    if (!entry.activeJobs.size || !entry.child.isRunning()) return false;
    // Status without an id neither consumes output nor withdraws a hook.
    // Fail closed on a malformed result, or if concurrent traffic raced it.
    const revision = entry.revision;
    entry.probe = Promise.resolve().then(async () => {
      if (!entry.child.isRunning() || this.sessions.get(entry.poolKey) !== entry) return;
      const reply = await entry.child.handleRpc({
        jsonrpc: '2.0', id: crypto.randomUUID(), method: 'tools/call',
        params: { name: 'job_status', arguments: {} },
      }, 2000);
      const jobs = reply?.result?.structuredContent?.jobs;
      if (revision !== entry.revision || entry.inFlight || !Array.isArray(jobs)
          || !jobs.every(job => typeof job?.job_id === 'string' && typeof job.status === 'string')) return;
      entry.activeJobs = new Set(jobs.filter(j => j.status === 'running').map(j => j.job_id));
    }).catch(() => {}).finally(() => { entry.probe = null; });
    return true;
  }

  _pickLruIdleKey() {
    let bestNonDefaultKey = null;
    let bestNonDefaultTime = Infinity;
    let defaultKey = null;
    for (const [key, entry] of this.sessions.entries()) {
      if (this._busy(entry)) continue;
      if (key === '__default__') {
        if (entry.onlyPrewarmed) return key;
        defaultKey = key;
        continue;
      }
      if (entry.lastUsedAt < bestNonDefaultTime) {
        bestNonDefaultTime = entry.lastUsedAt;
        bestNonDefaultKey = key;
      }
    }
    return bestNonDefaultKey || defaultKey;
  }

  reapIdle(now = this.now()) {
    for (const [key, entry] of [...this.sessions.entries()]) {
      if (this._busy(entry)) continue;
      if (key !== '__default__' && !entry.child.isRunning()) {
        this.sessions.delete(key);
        this._trackDrain(entry.child, 'exited');
        continue;
      }
      if (key === '__default__' && this.prewarmDefault) {
        continue;
      }
      if (now - entry.lastUsedAt >= this.idleTtlMs) {
        this.sessions.delete(key);
        this._trackDrain(entry.child, 'idle_timeout');
      }
    }
  }

  prewarmDefaultSession() {
    if (!this.prewarmDefault || this.closed) return;
    let entry = this.sessions.get('__default__');
    if (!entry) {
      const now = this.now();
      entry = {
        poolKey: '__default__',
        responseSessionId: this.defaultSessionId,
        child: this._createChild('__default__'),
        createdAt: now,
        lastUsedAt: now,
        inFlight: 0,
        onlyPrewarmed: true,
        activeJobs: new Set(),
      };
      this.sessions.set('__default__', entry);
    }
    entry.child.ensureStarted().catch((err) => {
      this.logger.error('[bridge] initial smart-explorer startup failed:', err.message);
    });
  }

  async execute(headers, parsedBody) {
    if (this.closed) {
      throw new Error('MCP session pool is shut down');
    }
    const { isBatch, items } = validateTopLevelEnvelope(parsedBody);
    const target = this.resolveSessionTarget(headers, items, true);
    const entry = this._acquireEntry(target);
    try {
      if (isBatch) {
        const results = [];
        for (const item of items) {
          const out = await this._rpc(entry, item);
          if (out !== null) results.push(out);
        }
        return {
          responseSessionId: entry.responseSessionId,
          body: results.length === 0 ? null : results,
        };
      }
      const out = await this._rpc(entry, items[0]);
      return {
        responseSessionId: entry.responseSessionId,
        body: out,
      };
    } finally {
      entry.inFlight = Math.max(0, entry.inFlight - 1);
      entry.lastUsedAt = this.now();
    }
  }

  async deleteSession(headers) {
    const target = this.resolveSessionTarget(headers, [], false);
    if (!target.explicit) {
      return { deleted: false };
    }
    const entry = this.sessions.get(target.poolKey);
    if (!entry) {
      return { deleted: false };
    }
    this.sessions.delete(target.poolKey);
    await this._trackDrain(entry.child, 'session_deleted');
    return { deleted: true };
  }

  stats() {
    let runningChildren = 0;
    for (const entry of this.sessions.values()) {
      if (entry.child.isRunning()) runningChildren += 1;
    }
    return {
      childRunning: runningChildren > 0,
      activeSessions: this.sessions.size,
      runningChildren,
      drainingChildren: this.draining.size,
      maxSessions: this.maxSessions,
      idleTtlMs: this.idleTtlMs,
    };
  }

  async shutdownAll(reason = 'shutdown') {
    this.closed = true;
    clearInterval(this.reaperTimer);
    const entries = [...this.sessions.values()];
    this.sessions.clear();
    for (const entry of entries) {
      this._trackDrain(entry.child, reason);
    }
    await Promise.allSettled([...this.draining.values()]);
  }
}
