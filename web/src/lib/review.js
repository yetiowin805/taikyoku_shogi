export const SCORE_LIMIT = 10000;

// Record entries are indexed by ply - 1. A loaded game can begin with either side.
export function updateRecord(rows, previous, result, { reset = false, played = false } = {}) {
  const { snapshot, move_record, search } = result;
  if (move_record) return move_record;
  const length = snapshot?.timeline_len ?? 0;
  if (!length) return [];

  const { last, next } = snapshot.recorded || {};
  // Navigation normally needs no changes. Keep adjacent moves usable with
  // older servers that only send the last and next labels.
  if (!reset && !played && length === rows.length &&
      (!last || rows[last.ply - 1]?.label === last.label) &&
      (!next || rows[next.ply - 1]?.label === next.label)) return rows;

  const record = reset ? [] : rows.slice(0, length);
  record.length = length;
  if (last && played) {
    const [file, rank] = last.path?.[0] || [];
    const piece = previous?.pieces?.find(p => p.file === file && p.rank === rank);
    const move = { ...last, piece_type: piece?.piece_type ?? last.piece_type };
    // Agent searches use the mover's perspective. Keep live readings in the
    // browser until reload, without changing the engine's save format.
    if (search?.score != null) {
      move.eval = absoluteScore(search.score, search.side);
      move.static_eval = absoluteScore(search.static_eval, search.side);
      move.nodes = search.nodes;
      move.live = true;
    }
    record[last.ply - 1] = move;
  } else if (last && record[last.ply - 1]?.label !== last.label) {
    record[last.ply - 1] = last;
  }
  if (next && record[next.ply - 1]?.label !== next.label) record[next.ply - 1] = next;
  return record;
}

export function reviewSeries(series, rows) {
  const live = [];
  for (const row of rows) {
    if (row?.live) {
      // Match the recorded plot's clipping. The move list retains the raw value.
      live.push({ ply: row.ply, side: row.side, eval: Math.max(-SCORE_LIMIT, Math.min(SCORE_LIMIT, row.eval)) });
    }
  }
  if (!live.length) return series;
  return { ...series, points: [...(series?.points || []), ...live] };
}

export function absoluteScore(score, side) {
  if (score == null) return null;
  return side === 'White' ? -score : score;
}

export function formatScore(score) {
  if (!Number.isFinite(score)) return '—';
  const n = Math.round(score);
  if (!n) return '0';
  return (n > 0 ? 'B+' : 'W+') + Math.abs(n);
}

// Analysis and review both use one-based board coordinates.
export function analysisPath(move) {
  if (move.path?.length >= 2) return move.path;
  const path = [[move.from_file, move.from_rank]];
  if (move.via_file != null && move.via_rank != null) path.push([move.via_file, move.via_rank]);
  path.push([move.to_file, move.to_rank]);
  return path;
}

export function moveText(move, separator = ' → ') {
  if (!move?.path?.length) return move?.label || '';
  return move.path.map(square => square.join(',')).join(separator) + (move.promoted ? ' +' : '');
}

export function moveArrows(move) {
  const path = move?.path || [];
  return path.slice(1).map(([to_file, to_rank], i) => ({
    from_file: path[i][0], from_rank: path[i][1], to_file, to_rank,
  }));
}

export function reviewKey(event, cursor, length) {
  if (!length || event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey ||
      event.shiftKey || event.isComposing || event.target?.isContentEditable ||
      event.target?.closest?.('input, textarea, select, [role="slider"], [role="textbox"], [role="listbox"], dialog')) return null;
  const target = { ArrowLeft: cursor - 1, ArrowRight: cursor + 1, Home: 0, End: length }[event.key];
  return Number.isInteger(target) ? Math.min(length, Math.max(target, 0)) : null;
}

// Fixed-height rows keep an 8,000-ply record as cheap to render as a short one.
export function visibleRows(length, top, height, rowHeight) {
  const first = Math.max(0, Math.floor(top / rowHeight) - 4);
  const end = Math.min(length + 1, Math.ceil((top + height) / rowHeight) + 4);
  return Array.from({ length: Math.max(0, end - first) }, (_, i) => first + i);
}

// A gauge needs a reading at the displayed position. Static scores belong to
// the position before the move, and a nearby trace sample can be many plies away.
export function positionScore(search, series, rows, cursor) {
  if (search?.score != null) {
    return { score: absoluteScore(search.score, search.side), source: 'Engine analysis' };
  }
  const last = rows[cursor - 1];
  if (last?.eval != null) return { score: last.eval, source: last.side + ' search' };
  if (series?.source === 'eval_trace') {
    const trace = series.points.find(point => point.ply === cursor && point.side == null);
    if (trace) return { score: trace.eval, source: 'Offline trace' };
  }
  const next = rows[cursor];
  if (next?.static_eval != null) return { score: next.static_eval, source: next.side + ' static evaluation' };
  return null;
}
