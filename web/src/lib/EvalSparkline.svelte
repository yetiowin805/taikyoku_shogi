<script>
  import { evalLines, nearestEval } from './evalSeries.js';
  import { formatScore } from './review.js';

  let { series, cursor, length, preview = $bindable(null), onGoto } = $props();

  const W = 360, H = 100;
  const left = 52, right = W - 10;
  let dragging = $state(false);
  let lines = $derived(evalLines(series));
  let scale = $derived(series.points.reduce((max, p) => Math.max(max, Math.abs(p.eval)), 1));
  let selected = $derived(preview ?? cursor);
  let readings = $derived(lines.map(line => ({ ...line, sample: nearestEval(line.points, selected) })));

  function x(ply) {
    return left + (right - left) * ply / Math.max(length, 1);
  }

  function y(score) {
    return H / 2 - score / scale * (H / 2 - 6);
  }

  function path(points) {
    return points.map(p => x(p.ply).toFixed(1) + ',' + y(p.eval).toFixed(1)).join(' ');
  }

  function scrub(e) {
    const rect = e.currentTarget.getBoundingClientRect();
    const px = (e.clientX - rect.left) * W / rect.width;
    preview = Math.round(Math.min(1, Math.max(0, (px - left) / (right - left))) * length);
  }

  function release() {
    dragging = false;
    preview = null;
  }
</script>

<div class="chart">
  <div class="heading">
    <strong>Evaluation</strong>
    <span>{series.source === 'eval_trace' ? 'Offline trace' : 'Game scores'} · Ply {selected}</span>
  </div>
  <svg
    viewBox="0 0 {W} {H}" preserveAspectRatio="none"
    role="img" aria-label="Game evaluations. B+ favors Black and W+ favors White. Use the move controls to navigate."
    onpointerdown={(e) => {
      if (e.button !== 0 || !e.isPrimary) return;
      dragging = true;
      e.currentTarget.setPointerCapture(e.pointerId);
      scrub(e);
    }}
    onpointermove={(e) => { if (e.isPrimary) scrub(e); }}
    onpointerup={(e) => {
      if (!dragging || !e.isPrimary) return;
      scrub(e);
      onGoto(preview);
      release();
    }}
    onpointercancel={release}
    onpointerleave={() => { if (!dragging) preview = null; }}
  >
    <rect x={left} y="0" width={right - left} height={H / 2} fill="#e6efe9" />
    <rect x={left} y={H / 2} width={right - left} height={H / 2} fill="#f3e9dc" />
    {#each [0, .25, .5, .75, 1] as fraction}
      {@const at = x(length * fraction)}
      <line x1={at} x2={at} y1="0" y2={H} stroke="#d6d7ca" />
    {/each}
    <line x1={left} x2={right} y1={H / 2} y2={H / 2} stroke="#9a9e91" />
    {#each series.focus_plies || [] as ply}
      <line x1={x(ply)} x2={x(ply)} y1="0" y2={H} stroke="#b88b43" stroke-opacity=".45" />
    {/each}
    {#each lines as line (line.label)}
      <polyline points={path(line.points)} stroke={line.color} stroke-width="1.65" fill="none"
        stroke-linejoin="round" stroke-dasharray={line.dashed ? '5 3' : undefined} />
    {/each}
    <line x1={x(cursor)} x2={x(cursor)} y1="0" y2={H} stroke="#203b31" stroke-width="2" />
    {#if preview != null}
      <line x1={x(preview)} x2={x(preview)} y1="0" y2={H} stroke="#203b31" stroke-dasharray="3 3" />
    {/if}
    {#each readings as line (line.label)}
      <circle cx={x(line.sample.ply)} cy={y(line.sample.eval)} r="3.4" fill={line.color} stroke="white" stroke-width="1.25" />
    {/each}
    <text x={left - 6} y="11">{formatScore(scale)}</text>
    <text x={left - 6} y={H / 2 + 4}>0</text>
    <text x={left - 6} y={H - 3}>{formatScore(-scale)}</text>
  </svg>
  <div class="legend">
    {#each readings as line (line.label)}
      <span style:color={line.color} title={line.label + ' · nearest plotted score at ply ' + line.sample.ply}>
        <i class:dashed={line.dashed}></i>
        {line.side || line.label}
        <b>{formatScore(line.sample.eval)}</b>
        <small>#{line.sample.ply}</small>
      </span>
    {/each}
  </div>
</div>

<style>
  .chart { padding: .6rem .75rem; border-top: 1px solid #d8d3c5; }
  .heading, .legend, .legend span { display: flex; align-items: center; }
  .heading, .legend { justify-content: space-between; flex-wrap: wrap; }
  .heading { font-size: .86rem; margin-bottom: .5rem; }
  .heading span, small { color: #66665b; font-size: .72rem; }
  svg { display: block; width: 100%; height: clamp(88px, 11vh, 118px); cursor: crosshair; touch-action: none; }
  text { text-anchor: end; fill: #5f655b; font: 11px sans-serif; }
  .legend { margin-top: .48rem; gap: .35rem; font-size: .75rem; }
  .legend span { gap: .27rem; }
  i { width: .95rem; border-top: 2px solid; }
  i.dashed { border-top-style: dashed; }
</style>
