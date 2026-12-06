#!/usr/bin/env node
import crypto from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  InvalidJsonRpcEnvelopeError,
  InvalidSessionHeaderError,
  PoolCapacityError,
  SessionPool,
} from './session-pool.mjs';
import { isValidJsonRpcId } from './stdio-child.mjs';

const MAX_BODY_BYTES = 8 * 1024 * 1024;
const PAYLOAD_TOO_LARGE_BODY = Buffer.from(JSON.stringify({ error: 'Payload Too Large' }), 'utf8');
const MAX_OVERFLOW_DRAIN_BYTES = 2 * 1024 * 1024;
const OVERFLOW_DRAIN_TIMEOUT_MS = 250;
const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));

function parsePositiveInt(raw, fallback, min, max = Number.MAX_SAFE_INTEGER) {
  if (raw === undefined || raw === null || raw === '') return fallback;
  const parsed = Number.parseInt(String(raw), 10);
  if (!Number.isFinite(parsed) || parsed < min) return fallback;
  return Math.min(max, parsed);
}

function parseBool(raw, fallback) {
  if (raw === undefined || raw === null || raw === '') return fallback;
  const lowered = String(raw).trim().toLowerCase();
  if (['0', 'false', 'no', 'off'].includes(lowered)) return false;
  if (['1', 'true', 'yes', 'on'].includes(lowered)) return true;
  return fallback;
}

export function loadConfigFromEnv(env = process.env) {
  return {
    listenHost: env.MCP_LISTEN_HOST || '127.0.0.1',
    listenPort: parsePositiveInt(env.MCP_LISTEN_PORT, 19879, 0, 65535),
    tokenFile: env.SMART_EXPLORER_MCP_TOKEN_FILE || path.join(SCRIPT_DIR, 'mcp.token'),
    seBin: env.SMART_EXPLORER_BIN || 'se',
    maxSessions: parsePositiveInt(env.MCP_MAX_SESSIONS, 16, 1, 64),
    idleTtlMs: parsePositiveInt(env.MCP_SESSION_IDLE_MS, 1_800_000, 1_000),
    reaperIntervalMs: parsePositiveInt(env.MCP_REAPER_INTERVAL_MS, 60_000, 250),
    requestTimeoutMs: parsePositiveInt(env.MCP_REQUEST_TIMEOUT_MS, 180_000, 1_000),
    shutdownGraceMs: parsePositiveInt(env.MCP_SHUTDOWN_GRACE_MS, 15_000, 200),
    prewarmDefault: parseBool(env.MCP_PREWARM_DEFAULT, true),
  };
}

function requestIdForError(parsed) {
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return null;
  return isValidJsonRpcId(parsed.id) ? parsed.id : null;
}

function createAuthChecker(expectedToken) {
  const expectedBuf = Buffer.from(`Bearer ${expectedToken}`, 'utf8');
  return function checkAuth(req) {
    const auth = req.headers.authorization;
    if (typeof auth !== 'string') return false;
    const buf = Buffer.from(auth, 'utf8');
    if (buf.length !== expectedBuf.length) return false;
    return crypto.timingSafeEqual(buf, expectedBuf);
  };
}

function sendPayloadTooLarge(req, res) {
  res.writeHead(413, {
    'Content-Type': 'application/json',
    'Content-Length': String(PAYLOAD_TOO_LARGE_BODY.length),
    Connection: 'close',
  });
  if (req.complete || req.readableEnded) {
    res.end(PAYLOAD_TOO_LARGE_BODY);
    return;
  }
  // Flush the complete 413 response before ending so Node's resOnFinish does not
  // synchronously destroy the socket while unread request bytes remain (which
  // triggers TCP RST / ECONNRESET on Windows before the client reads 413).
  res.write(PAYLOAD_TOO_LARGE_BODY);
  let drained = 0;
  let finished = false;
  const finish = (forceDestroy) => {
    if (finished) return;
    finished = true;
    clearTimeout(timer);
    req.removeListener('data', onDrain);
    req.removeListener('end', onEnd);
    req.removeListener('error', onClose);
    res.removeListener('close', onClose);
    if (!res.writableEnded) {
      res.end();
    }
    if (forceDestroy) {
      req.destroy();
    }
  };
  const onDrain = (chunk) => {
    drained += chunk.length;
    if (drained > MAX_OVERFLOW_DRAIN_BYTES) {
      finish(true);
    }
  };
  const onEnd = () => finish(false);
  const onClose = () => finish(false);
  const timer = setTimeout(() => finish(true), OVERFLOW_DRAIN_TIMEOUT_MS);
  timer.unref?.();
  req.on('data', onDrain);
  req.once('end', onEnd);
  req.once('error', onClose);
  res.once('close', onClose);
  req.resume();
}

function readBoundedBody(req, maxBytes) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    let totalBytes = 0;
    let settled = false;

    const finish = (err, value) => {
      if (settled) return;
      settled = true;
      req.removeListener('data', onData);
      req.removeListener('end', onEnd);
      req.removeListener('error', onError);
      if (err) reject(err);
      else resolve(value);
    };

    const onData = (chunk) => {
      totalBytes += chunk.length;
      if (totalBytes > maxBytes) {
        chunks.length = 0;
        req.pause();
        const err = new Error('Payload Too Large');
        err.code = 'PAYLOAD_TOO_LARGE';
        finish(err);
        return;
      }
      chunks.push(chunk);
    };

    const onEnd = () => finish(null, Buffer.concat(chunks, totalBytes));
    const onError = (err) => finish(err);

    req.on('data', onData);
    req.on('end', onEnd);
    req.on('error', onError);
  });
}

export function createBridgeServer(options = {}) {
  const token = typeof options.token === 'string' && options.token.trim()
    ? options.token.trim()
    : fs.readFileSync(options.tokenFile, 'utf8').trim();
  if (!token) {
    throw new Error(`Missing MCP bearer token${options.tokenFile ? ` in ${options.tokenFile}` : ''}`);
  }
  const checkAuth = createAuthChecker(token);
  const logger = options.logger || console;
  const pool = new SessionPool({
    seBin: options.seBin,
    seArgs: options.seArgs,
    maxSessions: options.maxSessions,
    idleTtlMs: options.idleTtlMs,
    reaperIntervalMs: options.reaperIntervalMs,
    requestTimeoutMs: options.requestTimeoutMs,
    shutdownGraceMs: options.shutdownGraceMs,
    coldStartRetryDelayMs: options.coldStartRetryDelayMs,
    prewarmDefault: options.prewarmDefault,
    childEnv: options.childEnv,
    preserveXdg: options.preserveXdg,
    logger,
    now: options.now,
    childFactory: options.childFactory,
  });

  if (options.prewarmDefault !== false) {
    pool.prewarmDefaultSession();
  }

  const server = http.createServer(async (req, res) => {
    const urlPath = (req.url || '/').split('?')[0];

    if (req.method === 'GET' && urlPath === '/health') {
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ ok: true, ...pool.stats() }));
      return;
    }

    if (urlPath !== '/mcp') {
      res.writeHead(404, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ error: 'Not Found' }));
      return;
    }

    if (req.headers.origin) {
      res.writeHead(403, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ error: 'Browser Origin header is forbidden' }));
      return;
    }

    if (!checkAuth(req)) {
      res.writeHead(401, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ error: 'Unauthorized' }));
      return;
    }

    if (req.method === 'DELETE') {
      try {
        await pool.deleteSession(req.headers);
        res.writeHead(204);
        res.end();
      } catch (err) {
        if (err instanceof InvalidSessionHeaderError) {
          res.writeHead(400, { 'Content-Type': 'application/json' });
          res.end(JSON.stringify({
            jsonrpc: '2.0',
            id: null,
            error: { code: -32600, message: err.message },
          }));
          return;
        }
        res.writeHead(500, { 'Content-Type': 'application/json' });
        res.end(JSON.stringify({
          jsonrpc: '2.0',
          id: null,
          error: { code: -32603, message: err instanceof Error ? err.message : String(err) },
        }));
      }
      return;
    }

    if (req.method !== 'POST') {
      res.writeHead(405, { 'Content-Type': 'application/json', Allow: 'POST, DELETE' });
      res.end(JSON.stringify({ error: 'Method Not Allowed' }));
      return;
    }

    const contentLengthHeader = req.headers['content-length'];
    if (contentLengthHeader !== undefined) {
      const declaredBytes = Number.parseInt(String(contentLengthHeader), 10);
      if (Number.isFinite(declaredBytes) && declaredBytes > MAX_BODY_BYTES) {
        sendPayloadTooLarge(req, res);
        return;
      }
    }

    let rawBody;
    try {
      rawBody = await readBoundedBody(req, MAX_BODY_BYTES);
    } catch (err) {
      if (err && err.code === 'PAYLOAD_TOO_LARGE') {
        sendPayloadTooLarge(req, res);
        return;
      }
      res.writeHead(400, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ jsonrpc: '2.0', id: null, error: { code: -32700, message: 'Parse error' } }));
      return;
    }

    let parsed;
    try {
      parsed = JSON.parse(rawBody.toString('utf8'));
    } catch {
      res.writeHead(400, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ jsonrpc: '2.0', id: null, error: { code: -32700, message: 'Parse error' } }));
      return;
    }

    try {
      const outcome = await pool.execute(req.headers, parsed);
      if (outcome.body === null) {
        res.writeHead(202, { 'Mcp-Session-Id': outcome.responseSessionId });
        res.end();
        return;
      }
      res.writeHead(200, {
        'Content-Type': 'application/json',
        'Mcp-Session-Id': outcome.responseSessionId,
      });
      res.end(JSON.stringify(outcome.body));
    } catch (err) {
      if (err instanceof InvalidSessionHeaderError || err instanceof InvalidJsonRpcEnvelopeError) {
        res.writeHead(400, { 'Content-Type': 'application/json' });
        res.end(JSON.stringify({
          jsonrpc: '2.0',
          id: err instanceof InvalidJsonRpcEnvelopeError ? requestIdForError(parsed) : null,
          error: { code: -32600, message: err.message },
        }));
        return;
      }
      if (err instanceof PoolCapacityError) {
        res.writeHead(503, { 'Content-Type': 'application/json', 'Retry-After': '2' });
        res.end(JSON.stringify({
          jsonrpc: '2.0',
          id: requestIdForError(parsed),
          error: { code: -32000, message: err.message },
        }));
        return;
      }
      res.writeHead(500, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({
        jsonrpc: '2.0',
        id: requestIdForError(parsed),
        error: { code: -32603, message: err instanceof Error ? err.message : String(err) },
      }));
    }
  });

  let closePromise = null;
  function close(reason = 'shutdown') {
    if (closePromise) return closePromise;
    closePromise = (async () => {
      const serverClosed = new Promise((resolve) => {
        if (!server.listening) {
          resolve();
          return;
        }
        server.close(() => resolve());
        server.closeIdleConnections?.();
      });
      await pool.shutdownAll(reason);
      server.closeAllConnections?.();
      await serverClosed;
    })();
    return closePromise;
  }

  return { server, pool, close };
}

function isDirectEntry() {
  if (!process.argv[1]) return false;
  try {
    return fs.realpathSync(fileURLToPath(import.meta.url)) === fs.realpathSync(path.resolve(process.argv[1]));
  } catch {
    return false;
  }
}

if (isDirectEntry()) {
  const config = loadConfigFromEnv(process.env);
  let bridge;
  try {
    bridge = createBridgeServer(config);
  } catch (err) {
    console.error(err instanceof Error ? err.message : String(err));
    process.exit(1);
  }

  bridge.server.listen(config.listenPort, config.listenHost, () => {
    console.log(
      `smart-explorer-mcp HTTP bridge listening on http://${config.listenHost}:${config.listenPort}/mcp (maxSessions=${config.maxSessions}, idleTtlMs=${config.idleTtlMs})`,
    );
  });

  let shuttingDown = false;
  for (const sig of ['SIGTERM', 'SIGINT']) {
    process.on(sig, () => {
      if (shuttingDown) return;
      shuttingDown = true;
      bridge.close(sig).finally(() => process.exit(0));
    });
  }
}
