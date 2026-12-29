import { N } from './board.js';

export function hasVia(move) {
  return move?.via_file != null && move?.via_rank != null;
}

function key(file, rank) {
  return `${file},${rank}`;
}

export function sameSquare(a, b) {
  return a?.file === b?.file && a?.rank === b?.rank;
}

// Every landing in order, without the origin. Only a Free Eagle has a path.
function landings(move) {
  if (move.path) return move.path.map(([file, rank]) => ({ file, rank }));
  const to = { file: move.to_file, rank: move.to_rank };
  return hasVia(move) ? [{ file: move.via_file, rank: move.via_rank }, to] : [to];
}

// Landings still to come after the chosen legs, or null if the move goes elsewhere.
export function remaining(move, legs) {
  const route = landings(move);
  return legs.every((leg, i) => sameSquare(leg, route[i])) ? route.slice(legs.length) : null;
}

// Show each reachable square once, even when promotion choices or paths overlap.
export function moveMarks(moves, pieces, legs = []) {
  const occupied = new Set(pieces.map(p => key(p.file, p.rank)));
  // Pieces taken by an earlier leg are gone.
  for (const leg of legs) occupied.delete(key(leg.file, leg.rank));
  const marks = new Map();
  let canStop = false;
  for (const move of moves) {
    const next = remaining(move, legs);
    if (!next) continue;
    if (!next.length) {
      canStop = true;
      continue;
    }
    const { file, rank } = next[0];
    const square = key(file, rank);
    if (!marks.has(square)) {
      marks.set(square, { file, rank, capture: occupied.has(square), stop: false });
    }
  }
  if (canStop) {
    const { file, rank } = legs.at(-1);
    marks.set(key(file, rank), { file, rank, capture: false, stop: true });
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
