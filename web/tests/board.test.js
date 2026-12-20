import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

import {
  CELL, N, SIZE, drawPiece, englishName, latinLabel, pieceName, rankName, squareAt, squareCenter,
} from '../src/lib/board.js';
import { pieceFaces } from '../src/lib/pieceFaces.js';

test('each engine type has a face and its back matches the actual promotion target', () => {
  // Read the two exhaustive Rust definitions so a new type or changed promotion
  // cannot silently fall back to a letter or show a stale inscription.
  const rust = readFileSync(new URL('../../src/piece.rs', import.meta.url), 'utf8')
    .replace(/\/\/.*/g, '');
  const types = rust.match(/pub enum PieceType\s*\{([^}]+)\}/)[1].match(/\w+/g).sort();
  const body = rust.match(/pub fn promotes_to\b[\s\S]*?match self\s*\{([^}]+)\}/)[1];
  const arms = /PieceType::(\w+)\s*=>\s*(?:Some\(PieceType::(\w+)\)|None)/g;
  const promotions = new Map([...body.matchAll(arms)].map(([, type, target]) => [type, target]));
  assert.deepEqual([...promotions.keys()].sort(), types);
  assert.deepEqual(Object.keys(pieceFaces).sort(), types);
  for (const type of types) {
    const target = promotions.get(type);
    const [front] = pieceFaces[type];
    assert.match(front, /^\p{Script=Han}{1,3}$/u, type);
    assert.deepEqual(pieceFaces[type], target ? [front, pieceFaces[target][0]] : [front], type);
  }
});

test('short symbols can collide or be empty, including on the back of a piece', () => {
  // Both types are CM. FlyingHawk, the promoted CrowMover, has an empty symbol.
  assert.deepEqual(pieceFaces.CrowMover, ['烏行', '飛鷹']);
  assert.deepEqual(pieceFaces.ClimbingMonkey, ['登猿', '猛鹿']);
  assert.deepEqual(pieceFaces.Pawn, ['歩兵', '金将']);
  assert.deepEqual(pieceFaces.GoldGeneral, ['金将', '飛車']);
  assert.equal(latinLabel({ symbol: '', piece_type: 'FlyingHawk' }), 'FH');
  assert.equal(englishName('LeftMountainEagle'), 'Left Mountain Eagle');
});

function render(piece, kanji = true) {
  const letters = [];
  let angle = 0;
  const ctx = {
    save() {}, restore() {}, translate() {}, scale() {}, beginPath() {},
    moveTo() {}, lineTo() {}, closePath() {}, fill() {}, stroke() {},
    rotate(radians) { angle += radians; },
    fillText(text) { letters.push(text); },
  };
  drawPiece(ctx, { file: 12, rank: 11, color: 'Black', ...piece }, kanji, false);
  return { letters, angle: angle % (2 * Math.PI), ink: ctx.fillStyle };
}

test('kanji use current type and rotate for White, ABC keeps the base symbol upright', () => {
  const promoted = { symbol: 'P', piece_type: 'GoldGeneral', promoted: true, color: 'White' };
  const gold = render(promoted);
  assert.deepEqual(gold.letters, ['金']);
  assert.equal(gold.angle, Math.PI);
  assert.notEqual(gold.ink, render({ ...promoted, promoted: false }).ink);
  assert.equal(gold.ink, render({ ...promoted, color: 'Black' }).ink);
  assert.deepEqual(render(promoted, false).letters, ['+P']);
  assert.equal(render(promoted, false).angle, 0);
  assert.deepEqual(render({ piece_type: 'LeftHowlingDog' }).letters, ['左', '𠵇犬']);
  assert.deepEqual(render({ piece_type: 'FutureType', symbol: 'XY' }).letters, ['XY']);
});

test('zoomed and scrolled pointer positions use the same grid as the tiles and arrows', () => {
  for (const width of [346, 945.5, 3500]) {
    const rect = { left: -173.5, top: 50, width, height: width };
    const hit = (x, y) => squareAt(rect, rect.left + x * width / SIZE, rect.top + y * width / SIZE);
    for (let file = 1; file <= N; file++) {
      for (let rank = 1; rank <= N; rank++) {
        const { x, y } = squareCenter(file, rank);
        assert.deepEqual(hit(x, y), { file, rank });
      }
    }
    const { x, y } = squareCenter(36, 1);
    assert.ok(x < SIZE / 2 && y < SIZE / 2);
    assert.equal(hit(x - CELL, y), null);
    assert.equal(hit(x, y - CELL), null);
    assert.equal(hit(SIZE - x + CELL, y), null);
    assert.equal(hit(x, SIZE - y + CELL), null);
  }
});

test('rank numerals span all three decades', () => {
  assert.deepEqual([1, 10, 13, 20, 36].map(rankName), ['一', '十', '十三', '二十', '三十六']);
});

test('review and analysis labels follow the board and keep an English accessible name', () => {
  assert.deepEqual(pieceName('DragonKing', true), { title: 'Dragon King', text: '龍王', lang: 'ja' });
  assert.deepEqual(pieceName('DragonKing', false), { title: 'Dragon King', text: 'Dragon King', lang: 'en' });
  assert.deepEqual(pieceName('NewPiece', true), { title: 'New Piece', text: 'New Piece', lang: 'en' });
});
