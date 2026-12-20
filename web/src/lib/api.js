const BASE = '/api';

async function req(path, options = {}) {
  const res = await fetch(`${BASE}${path}`, {
    headers: { 'Content-Type': 'application/json', ...(options.headers || {}) },
    ...options,
  });
  const data = await res.json();
  return data;
}

export async function getState() {
  return req('/state');
}

export async function newGame() {
  return req('/new', { method: 'POST', body: '{}' });
}

export async function listGames() {
  return req('/list');
}

export async function listModels() {
  return req('/models');
}

export async function loadGame(filename) {
  return req('/load', { method: 'POST', body: JSON.stringify({ filename }) });
}

export async function gotoPly(ply) {
  return req('/goto', { method: 'POST', body: JSON.stringify({ ply }) });
}

export async function forward(n = 1) {
  return req('/forward', { method: 'POST', body: JSON.stringify({ n }) });
}

export async function back(n = 1) {
  return req('/back', { method: 'POST', body: JSON.stringify({ n }) });
}

export async function getMoves(file, rank) {
  const q =
    file != null && rank != null
      ? `?file=${file}&rank=${rank}&compact=true`
      : '';
  return req(`/moves${q}`);
}

export async function applyMove(body) {
  return req('/move', { method: 'POST', body: JSON.stringify(body) });
}

/** @param {string} agent @param {{ depth?: number, model?: string, max_time_ms?: number, quiescence_depth?: number }} [opts] */
export async function suggest(agent = 'mi', opts = {}) {
  return req('/suggest', {
    method: 'POST',
    body: JSON.stringify({ agent, ...opts }),
  });
}

/** @param {string} agent @param {{ depth?: number, model?: string, max_time_ms?: number, quiescence_depth?: number }} [opts] */
export async function playAgent(agent = 'mi', opts = {}) {
  return req('/play', {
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
  return req('/save', {
    method: 'POST',
    body: JSON.stringify({ filename: filename || null }),
  });
}
