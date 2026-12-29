import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';
import * as gestures from '../src/lib/gestures.js';
import { updateRecord } from '../src/lib/review.js';

// Execute the real component handlers with API stubs. Rendering and effects are
// deliberately excluded; these tests cover gesture state and request routing.
const source = readFileSync(new URL('../src/App.svelte', import.meta.url), 'utf8')
  .split('<script>')[1].split('</script>')[0].replace(/^\s*import .*;$/gm, '');
function app() {
  const sent = [];
  const snapshot = { turn: 'Black', cursor: 1, pieces: [] };
  const result = { ok: true, snapshot, message: 'ok' };
  const api = Object.fromEntries(['newGame', 'loadGame', 'back', 'forward', 'gotoPly', 'playAgent']
    .map(name => [name, async () => result]));
  api.applyMove = async body => { sent.push(body); return result; };
  const context = vm.createContext({ api, ...gestures, updateRecord, $state: Object.assign(x => x, { raw: x => x }),
    $derived: Object.assign(x => x, { by: () => undefined }), $effect: () => {} });
  vm.runInContext(source, context);
  const run = code => vm.runInContext(code, context);
  const get = code => JSON.parse(run(`JSON.stringify(${code})`));
  run(`snapshot = {turn: 'Black', pieces: [{file: 10, rank: 10, color: 'Black', piece_type: 'Pawn', symbol: 'P', promotion_symbol: 'G'}]};
    boardPieces = snapshot.pieces;
    selected = {file: 10, rank: 10};
    pendingMoves = [{to_file: 10, to_rank: 11, promoted: false}, {to_file: 10, to_rank: 11, promoted: true}];
    highlights = currentMarks();`);
  return { run, get, sent };
}
function cleared(a) {
  assert.deepEqual(a.get('[selected, highlights, pendingMoves, legs, promoPrompt]'), [null, [], [], [], null]);
}

test('deselecting and completing a move clear the whole gesture', async () => {
  const a = app();
  await a.run('onCellClick({file: 10, rank: 10})');
  cleared(a);
  const b = app();
  await b.run('sendMove(pendingMoves.filter(m => !m.promoted), false, null)');
  assert.equal(b.sent.length, 1);
  assert.equal(b.sent[0].direct, true);
  cleared(b);
});

for (const action of ['onNew()', 'onLoad()', 'stepBack()', 'stepForward()', 'doGoto(1)', 'playOnce()', 'runAgentIfNeeded()']) {
  test(`${action} clears gestures and updates the snapshot`, async () => {
    const a = app();
    a.run("selectedGame = 'test'; autoPlay = true; blackController = 'mi'; legs = [{file: 10, rank: 11}]; promoPrompt = {};");
    await a.run(action);
    cleared(a);
    assert.equal(a.get('snapshot.cursor'), 1);
  });
}

test('dismissal consumes the click and restores direct or second-leg highlights', async () => {
  for (const twoStep of [false, true]) {
    const a = app();
    if (twoStep) a.run(`legs = [{file: 11, rank: 10}]; pendingMoves = pendingMoves.map(m => ({...m, via_file: 11, via_rank: 10}));`);
    const expected = a.get('currentMarks()');
    a.run('offerPromotion(pendingMoves, legs[0] ?? null)');
    assert.equal(a.get('promoPrompt.pieceType'), 'Pawn');
    assert.equal(a.get('promoPrompt.promotionSymbol'), 'G');
    // The source square would otherwise deselect or back out of the first leg.
    await a.run('onCellClick({file: 10, rank: 10})');
    assert.equal(a.get('promoPrompt'), null);
    assert.deepEqual(a.get('highlights'), expected);
    assert.deepEqual(a.get('selected'), {file: 10, rank: 10});
    assert.equal(a.get('legs.length'), twoStep ? 1 : 0);
    assert.equal(a.sent.length, 0);
  }
});

test('compact piece selection updates hints without replacing the position or chart', async () => {
  const a = app();
  const before = a.get('snapshot');
  a.run("function englishName(name) { return name; } evalSeries = { points: [1] }; api.getMoves = async () => ({ok:true, moves:[{to_file:9, to_rank:11}]})");
  await a.run('selectPiece(10, 10, snapshot.pieces[0])');
  assert.deepEqual(a.get('snapshot'), before);
  assert.deepEqual(a.get('evalSeries'), { points: [1] });
  assert.deepEqual(a.get('highlights'), [{file:9, rank:11, capture:false, stop:false}]);
});

test('promotion choices send the selected path and promotion flag', async () => {
  for (const promote of [true, false]) {
    const a = app();
    a.run('pendingMoves = pendingMoves.map(m => ({...m, via_file: 11, via_rank: 10})); offerPromotion(pendingMoves, {file: 11, rank: 10})');
    await a.run(promote ? 'onCellClick({file: promoPrompt.file, rank: promoPrompt.rank})' : 'onCellClick({file: promoPrompt.popFile, rank: promoPrompt.popRank})');
    assert.equal(a.sent[0].promote, promote);
    assert.equal(a.sent[0].via_file, 11);
    assert.equal(a.sent[0].direct, false);
    cleared(a);
  }
});

test('move marks combine promotion variants and filter continuations by the chosen leg', () => {
  const first = { file: 11, rank: 10 };
  const second = { file: 12, rank: 10 };
  const path = { via_file: 11, via_rank: 10, to_file: 12, to_rank: 10 };
  const moves = [
    { to_file: 11, to_rank: 10 }, path, { ...path, promoted: true },
    { ...path, via_rank: 9, to_rank: 8 },
  ];
  const pieces = [first, second];
  assert.deepEqual(gestures.moveMarks(moves, pieces), [
    { ...first, capture: true, stop: false },
    { file: 11, rank: 9, capture: false, stop: false },
  ]);
  assert.deepEqual(gestures.moveMarks(moves, pieces, [first]), [
    { ...second, capture: true, stop: false },
    { ...first, capture: false, stop: true },
  ]);
  assert.deepEqual(gestures.moveMarks(moves, pieces, [{ file: 11, rank: 9 }]), [
    { file: 12, rank: 8, capture: false, stop: false },
  ]);
});

test('clicking through a Free Eagle route chooses what it captures', async () => {
  // Enemies on 10,11 and 10,12. Routes as the server lists them.
  const moves = [
    { to_file: 10, to_rank: 11 },
    { to_file: 10, to_rank: 12, path: [[10, 12]] },
    { to_file: 10, to_rank: 10, path: [[10, 11], [10, 10]] },
    { to_file: 10, to_rank: 12, path: [[10, 11], [10, 12]] },
    { to_file: 10, to_rank: 13, path: [[10, 11], [10, 13]] },
    { to_file: 10, to_rank: 13, path: [[10, 12], [10, 13]] },
    { to_file: 10, to_rank: 13, path: [[10, 11], [10, 12], [10, 13]] },
  ].map(m => ({ ...m, promoted: false }));
  for (const [clicks, to, index] of [
    [[11, 11], 11, null],
    [[12, 12], 12, 0],
    [[11, 12, 12], 12, 1],
    [[11, 10], 10, null],
    [[11, 13], 13, 0],
    [[12, 13], 13, 1],
    [[11, 12, 13], 13, 2],
  ]) {
    const a = app();
    a.run(`pendingMoves = ${JSON.stringify(moves)}`);
    for (const rank of clicks) await a.run(`onCellClick({file: 10, rank: ${rank}})`);
    assert.equal(a.sent.length, 1, `${clicks}`);
    assert.deepEqual([a.sent[0].to_rank, a.sent[0].path_index, a.sent[0].direct], [to, index, true], `${clicks}`);
    cleared(a);
  }
  const a = app();
  a.run(`pendingMoves = ${JSON.stringify(moves)}`);
  await a.run('onCellClick({file: 10, rank: 11})');
  await a.run('onCellClick({file: 20, rank: 20})');
  assert.deepEqual(a.get('[legs, selected]'), [[], { file: 10, rank: 10 }]);
  assert.equal(a.sent.length, 0);
});

test('decline square avoids pieces and edges, including crowded positions', () => {
  const pieces = [{ file: 2, rank: 1 }, { file: 1, rank: 2 }];
  const square = gestures.declineSquare(1, 1, [{ file: 1, rank: 1 }], pieces);
  assert.ok(square.file >= 1 && square.rank >= 1);
  assert.ok(square.file + square.rank > 3);
  const full = Array.from({ length: 1296 }, (_, i) => ({ file: i % 36 + 1, rank: Math.floor(i / 36) + 1 }));
  assert.equal(gestures.declineSquare(1, 1, [], full), null);
});

test('loading and stepping back pause controllers before they can overwrite the record', async () => {
  for (const action of ['onLoad()', 'stepBack()']) {
    const a = app();
    a.run("selectedGame = 'test'; autoPlay = true; runActive = true; analysisSearch = { score: 20 };");
    await a.run(action);
    assert.deepEqual(a.get('[autoPlay, runActive, analysisSearch]'), [false, false, null]);
  }
});

test('navigation sends one request at a time and recovers from a failed jump', async () => {
  const a = app();
  a.run('let calls = 0; let finish; api.gotoPly = () => { calls++; return new Promise(resolve => finish = resolve); }');
  const first = a.run('doGoto(3)');
  assert.equal(await a.run('doGoto(4)'), false);
  assert.equal(a.get('calls'), 1);
  a.run("finish({ok:true, message:'ok', snapshot:{cursor:3}})");
  assert.equal(await first, true);
  a.run("api.gotoPly = async () => { throw Error('offline'); }");
  assert.equal(await a.run('doGoto(4)'), false);
  assert.equal(a.get('navigating'), false);
  assert.equal(await a.run('stepBack()'), true);
});

test('a failed new game preserves the current board and cannot start a run', async () => {
  const a = app();
  const before = a.get('snapshot');
  a.run("moveRecord = [{ply:1}]; evalSeries = {points:[1]}; blackSearch = {score: 30}; api.newGame = async () => ({ok:false, message:'offline'})");
  await a.run("startRun('ab', 'ab', 'test')");
  assert.deepEqual(a.get('snapshot'), before);
  assert.deepEqual(a.get('[moveRecord, evalSeries, blackSearch]'), [[{ply:1}], {points:[1]}, {score:30}]);
  assert.deepEqual(a.get('[autoPlay, runActive, blackController]'), [false, false, 'human']);
  assert.match(a.get('logLines[0]'), /offline/);
});

test('an agent failure pauses autoplay and releases the busy flag', async () => {
  const a = app();
  a.run("autoPlay = runActive = true; blackController = 'mi'; api.playAgent = async () => ({ok:false, message:'offline'})");
  await a.run('runAgentIfNeeded()');
  assert.deepEqual(a.get('[autoPlay, runActive, busy, snapshot.turn]'), [false, false, false, 'Black']);
  assert.match(a.get('logLines[0]'), /offline/);
});

test('the final poll can revise the selected line at the same completed depth', async () => {
  const a = app();
  await a.run(`
    mode = 'analysis';
    analysisActive = true;
    analysisSearch = { depth: 2, nodes: 40, score: 15, static_eval: 0 };
    api.startAnalysis = async () => ({ ok: true, job_id: 1 });
    api.getAnalysis = async () => ({
      ok: true, running: false, search: { ...analysisSearch, selected_depth: 3, static_eval: 77 },
    });
    runAnalysis(analysisEpoch);
  `);
  assert.deepEqual(a.get('[analysisSearch.selected_depth, analysisSearch.static_eval, analysisActive]'),
    [3, 77, false]);
});
