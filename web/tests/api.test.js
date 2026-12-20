import assert from 'node:assert/strict';
import test from 'node:test';
import { getState, newGame, startAnalysis } from '../src/lib/api.js';

test('connection errors, unexpected payloads and HTTP failures are handled as failed commands', async t => {
  const fetch = t.mock.method(globalThis, 'fetch', async () => { throw Error('offline'); });
  const failed = await newGame();
  assert.equal(failed.ok, false);
  assert.match(failed.message, /new.*offline/);
  fetch.mock.mockImplementation(async () => new Response('<html>', { status: 502 }));
  assert.match((await getState()).message, /HTTP 502/);
  for (const body of ['not JSON', 'null', '{}', '{"ok":true}', '{"ok":true,"snapshot":{}}']) {
    fetch.mock.mockImplementation(async () => new Response(body));
    assert.equal((await getState()).ok, false);
  }
});

test('preserve structured server errors, valid boards and accepted analysis jobs', async t => {
  const error = { ok: false, message: 'Game not found', snapshot: { pieces: [] } };
  const fetch = t.mock.method(globalThis, 'fetch', async () => Response.json(error, { status: 404 }));
  assert.deepEqual(await getState(), error);
  const success = { ok: true, snapshot: { pieces: [] } };
  fetch.mock.mockImplementation(async () => Response.json(success));
  assert.deepEqual(await newGame(), success);
  const job = { ok: true, job_id: 7 };
  fetch.mock.mockImplementation(async () => Response.json(job, { status: 202 }));
  assert.deepEqual(await startAnalysis(), job);
});
