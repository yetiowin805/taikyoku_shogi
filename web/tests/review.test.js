import assert from 'node:assert/strict';
import test from 'node:test';
import {
  absoluteScore, analysisPath, formatScore, moveArrows, moveText, positionScore, reviewKey,
  reviewSeries, updateRecord, visibleRows,
} from '../src/lib/review.js';

const first = { ply: 1, side: 'White', label: '3,4 -> 3,5', path: [[3, 4], [3, 5]], piece_type: 'Pawn', eval: 18 };
const second = { ply: 2, side: 'Black', label: '1,32 -> 1,31', eval: -9 };
const full = [first, second];

test('load and reload hydrate all moves, navigation keeps names, new game clears them', () => {
  const loaded = updateRecord([], null, { move_record: full });
  const snapshot = { timeline_len: 2, recorded: { last: { ...first, piece_type: null }, next: second } };
  assert.equal(updateRecord(loaded, null, { snapshot }), full);
  assert.equal(loaded[0].piece_type, 'Pawn');
  assert.deepEqual(updateRecord(loaded, snapshot, { snapshot: { timeline_len: 0 } }), []);
  assert.deepEqual(updateRecord(loaded, snapshot, { move_record: [] }), []);
});

test('a played move replaces the old continuation, even if the length is unchanged', () => {
  const previous = { pieces: [{ file: 4, rank: 28, piece_type: 'Rook' }] };
  const move = { ply: 2, label: '4,28 -> 4,26', path: [[4, 28], [4, 26]], side: 'Black' };
  const snapshot = { timeline_len: 2, recorded: { last: move } };
  const record = updateRecord(full, previous, { snapshot }, { played: true });
  assert.equal(record.length, 2);
  assert.equal(record[1].piece_type, 'Rook');
  assert.equal(record[1].eval, undefined);
  assert.equal(full[1], second);
  assert.equal(reviewSeries(null, record), null);
});

test('live search scores are converted once, survive navigation and only clip on the plot', () => {
  const snapshot = { timeline_len: 1, recorded: { last: { ...first, eval: null } } };
  const search = { side: 'White', score: 30000, static_eval: -100, nodes: 920 };
  const record = updateRecord(full, null, { snapshot, search }, { played: true });
  assert.equal(record.length, 1);
  assert.equal(record[0].eval, -30000);
  assert.equal(record[0].static_eval, 100);
  assert.equal(record[0].nodes, 920);
  assert.deepEqual(reviewSeries(null, record).points, [{ side: 'White', ply: 1, eval: -10000 }]);
  assert.equal(updateRecord(record, snapshot, { snapshot }), record);
  assert.equal(absoluteScore(null, 'White'), null);
  assert.equal(formatScore(absoluteScore(-6, 'White')), 'B+6');
  assert.equal(formatScore(absoluteScore(-6, 'Black')), 'W+6');
  assert.equal(formatScore(0), '0');
  assert.equal(formatScore(null), '—');
});

test('older responses fill only visited moves and never reuse another game on load', () => {
  const snapshot = { timeline_len: 2, recorded: { next: first } };
  const partial = updateRecord(full, null, { snapshot }, { reset: true });
  assert.equal(partial[1], undefined);
  const visited = updateRecord(partial, snapshot, { snapshot: { timeline_len: 2, recorded: { last: second } } });
  assert.deepEqual(visited, full);
  assert.equal(moveText({ label: '3,4 -> 3,5' }), first.label);
  assert.deepEqual(moveArrows(undefined), []);
});

test('multi-leg moves keep all intermediate squares, returns and promotion', () => {
  const entry = { path: [[1, 9], [2, 8], [4, 6], [1, 9]], promoted: true };
  assert.equal(moveText(entry), '1,9 → 2,8 → 4,6 → 1,9 +');
  const arrows = moveArrows(entry);
  assert.equal(arrows.length, 3);
  assert.deepEqual(arrows[2], { from_file: 4, from_rank: 6, to_file: 1, to_rank: 9 });
});

test('keyboard review respects editable fields, modifier keys, IME and game bounds', () => {
  const key = (key, other = {}) => reviewKey({ key, ...other }, 8, 100);
  assert.equal(key('Home'), 0);
  assert.equal(key('End'), 100);
  assert.equal(key('ArrowRight'), 9);
  assert.equal(key('ArrowLeft'), 7);
  assert.equal(key('ArrowRight', { target: { closest: () => true } }), null);
  assert.equal(key('Home', { target: { isContentEditable: true } }), null);
  assert.equal(key('ArrowLeft', { altKey: true }), null);
  assert.equal(key('ArrowLeft', { isComposing: true }), null);
  assert.equal(key('Enter'), null);
  assert.equal(reviewKey({ key: 'ArrowLeft' }, 0, 1), 0);
  assert.equal(reviewKey({ key: 'ArrowRight' }, 1, 1), 1);
  assert.equal(reviewKey({ key: 'ArrowRight' }, 0, 0), null);
});

test('long records keep a bounded window including the start and last position', () => {
  const start = visibleRows(9000, 0, 238, 34);
  assert.equal(start[0], 0);
  assert.ok(start.length < 20);
  const middle = visibleRows(9000, 34 * 3721, 238, 34);
  assert.ok(middle.includes(3725));
  assert.ok(middle.length < 20);
  const end = visibleRows(9000, 34 * 8994, 238, 34);
  assert.equal(end.at(-1), 9000);
});

test('gauge favors current analysis, then exact game data, never a nearby sample', () => {
  const series = { source: 'eval_trace', points: [{ ply: 0, eval: 42 }, { ply: 10, eval: -331 }] };
  assert.equal(positionScore({ score: 61, side: 'White' }, series, full, 1).score, -61);
  assert.equal(positionScore(null, series, full, 1).score, 18);
  assert.equal(positionScore(null, series, [], 0).score, 42);
  assert.equal(positionScore(null, series, [], 8), null);
  const onlyStatic = [{ side: 'White', static_eval: 34 }];
  assert.equal(positionScore(null, null, onlyStatic, 0).score, 34);
  assert.equal(positionScore(null, null, onlyStatic, 1), null);
});

test('analysis names and arrows distinguish return paths with identical endpoints', () => {
  const direct = { from_file: 3, from_rank: 2, to_file: 5, to_rank: 2 };
  assert.deepEqual(analysisPath(direct), [[3, 2], [5, 2]]);
  assert.deepEqual(analysisPath({ ...direct, via_file: 4, via_rank: 1 }), [[3, 2], [4, 1], [5, 2]]);
  const route = path => analysisPath({ ...direct, to_file: 3, path });
  const a = route([[3, 2], [4, 2], [5, 2], [4, 2], [3, 2]]);
  const b = route([[3, 2], [2, 2], [3, 2]]);
  assert.notEqual(moveText({ path: a }), moveText({ path: b }));
  assert.equal(moveArrows({ path: a }).length, 4);
});
