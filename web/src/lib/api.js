const BASE = '/api';

async function req(path, options = {}) {
  const url = `${BASE}${path}`;
  let res;
  try {
    res = await fetch(url, {
      ...options,
      headers: { 'Content-Type': 'application/json', ...options.headers },
    });
  } catch (error) {
    return { ok: false, message: `${url}: ${error.message || error}` };
  }

  const data = await res.json().catch(() => null);
  if (data?.ok === false) return data;
  if (!res.ok || data?.ok !== true) {
    const reason = res.ok ? 'Invalid server response' : `HTTP ${res.status}`;
    return { ok: false, message: `${url}: ${reason}` };
  }
  return data;
}

// Commands that can update the board need a complete position to succeed.
async function command(path, options) {
  const result = await req(path, options);
  if (result.ok && !Array.isArray(result.snapshot?.pieces)) {
    return { ok: false, message: `${BASE}${path}: Missing board position` };
  }
  return result;
}

export async function getState() {
  return command('/state');
}

export async function newGame() {
  return command('/new', { method: 'POST', body: '{}' });
}

export async function listGames() {
  return req('/list');
}

export async function listModels() {
  return req('/models');
}

export async function loadGame(filename) {
  return command('/load', { method: 'POST', body: JSON.stringify({ filename }) });
}

export async function gotoPly(ply) {
  return command('/goto', { method: 'POST', body: JSON.stringify({ ply }) });
}

export async function forward(n = 1) {
  return command('/forward', { method: 'POST', body: JSON.stringify({ n }) });
}

export async function back(n = 1) {
  return command('/back', { method: 'POST', body: JSON.stringify({ n }) });
}

export async function getMoves(file, rank) {
  const q =
    file != null && rank != null
      ? `?file=${file}&rank=${rank}&compact=true`
      : '';
  return req(`/moves${q}`);
}

export async function applyMove(body) {
  return command('/move', { method: 'POST', body: JSON.stringify(body) });
}

/** @param {string} agent @param {{ depth?: number, model?: string, max_time_ms?: number, quiescence_depth?: number }} [opts] */
export async function suggest(agent = 'mi', opts = {}) {
  return command('/suggest', {
    method: 'POST',
    body: JSON.stringify({ agent, ...opts }),
  });
}

/** @param {string} agent @param {{ depth?: number, model?: string, max_time_ms?: number, quiescence_depth?: number }} [opts] */
export async function playAgent(agent = 'mi', opts = {}) {
  return command('/play', {
    method: 'POST',
    body: JSON.stringify({ agent, ...opts }),
  });
}

export async function startAnalysis(opts = {}) {
  return req('/analysis/start', {
    method: 'POST',
    body: JSON.stringify({ agent: 'ab', ...opts }),
  });
}

export async function getAnalysis(jobId) {
  return req(`/analysis/state?job_id=${encodeURIComponent(jobId)}`);
}

export async function stopAnalysis(jobId) {
  return req('/analysis/stop', {
    method: 'POST',
    body: JSON.stringify({ job_id: jobId }),
  });
}

export async function saveGame(filename) {
  return command('/save', {
    method: 'POST',
    body: JSON.stringify({ filename: filename || null }),
  });
}
