import { N } from './board.js';

export function hasVia(move) {
  return move?.via_file != null && move?.via_rank != null;
}

function key(file, rank) {
  return `${file},${rank}`;
}

// Show each reachable square once, even when promotion choices or paths overlap.
export function moveMarks(moves, pieces, leg = null) {
  const occupied = new Set(pieces.map(p => key(p.file, p.rank)));
  const marks = new Map();
  let canStop = false;
  for (const move of moves) {
    const via = hasVia(move);
    if (leg) {
      if (!via) {
        if (move.to_file === leg.file && move.to_rank === leg.rank) canStop = true;
        continue;
      }
      if (move.via_file !== leg.file || move.via_rank !== leg.rank) continue;
    }
    const file = via && !leg ? move.via_file : move.to_file;
    const rank = via && !leg ? move.via_rank : move.to_rank;
    const square = key(file, rank);
    if (!marks.has(square)) {
      marks.set(square, { file, rank, capture: occupied.has(square), stop: false });
    }
  }
  if (canStop) {
    const { file, rank } = leg;
    const square = key(file, rank);
    const existing = marks.get(square);
    if (existing) existing.stop = true;
    else marks.set(square, { file, rank, capture: false, stop: true });
  }
  return [...marks.values()];
}

export function declineSquare(file, rank, avoid, pieces) {
  const blocked = new Set(
    [...avoid, ...pieces].map((s) => `${s.file},${s.rank}`),
  );
  // Prefer adjacent cells, then the nearest empty cell on a crowded board.
  for (let distance = 1; distance <= 2 * (N - 1); distance++) {
    for (let dx = -distance; dx <= distance; dx++) {
      const dy = distance - Math.abs(dx);
      for (const y of new Set([rank - dy, rank + dy])) {
        const x = file + dx;
        if (x >= 1 && x <= N && y >= 1 && y <= N && !blocked.has(`${x},${y}`)) {
          return { file: x, rank: y };
        }
      }
    }
  }
  return null;
}
