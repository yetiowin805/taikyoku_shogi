// Colors identify the evaluating agent, independently of which side is ahead.
const STYLES = [
  { side: 'Black', label: 'Black agent', color: '#1d4ed8', dashed: false },
  { side: 'White', label: 'White agent', color: '#b45309', dashed: true },
  { side: null, label: 'Eval trace', color: '#516057', dashed: false },
];

export function evalLines(series) {
  const points = series?.points || [];
  return STYLES.map(style => ({
    ...style,
    label: style.side ? style.label : series?.source === 'eval_trace' ? 'Eval trace' : 'Unattributed',
    // Use the recorded mover, not ply parity: games can start with White and
    // samples can be missing. Offline traces have no per-agent attribution.
    // Sort the filtered copy once, even for out-of-order offline samples.
    points: points.filter(point => (point.side ?? null) === style.side)
      .sort((a, b) => a.ply - b.ply),
  })).filter(line => line.points.length);
}

function lowerBound(points, ply) {
  let lo = 0;
  let hi = points.length;
  while (lo < hi) {
    const mid = Math.floor((lo + hi) / 2);
    if (points[mid].ply < ply) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

// Input is a line from evalLines, ordered by ply. On ties prefer the earlier
// ply and, for repeated samples at that ply, its first measurement.
export function nearestEval(points, ply) {
  if (!points.length) return null;
  const i = lowerBound(points, ply);
  if (!i) return points[0];
  const left = points[i - 1];
  const right = points[i];
  if (right && right.ply - ply < ply - left.ply) return right;
  if (i > 1 && points[i - 2].ply === left.ply) return points[lowerBound(points, left.ply)];
  return left;
}
