<script>
  import PieceName from './PieceName.svelte';
  import { absoluteScore, formatScore, moveText } from './review.js';

  let {
    kanji = false,
    active = $bindable(false),
    models = [],
    model = $bindable('ab-seed.json'),
    maxDepth = $bindable(16),
    qDepth = $bindable(2),
    cpuPercent = $bindable(100),
    lineCount = $bindable(3),
    candidateIndex = $bindable(null),
    pieces = [],
    search = null,
    elapsedMs = 0,
    status = 'Ready',
    onStart = () => {},
    onStop = () => {},
    onRestart = () => {},
  } = $props();

  const compact = new Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 });
  let pinned = $state(null);
  let hovering = $state(null);
  let score = $derived(absoluteScore(search?.score, search?.side));
  let nps = $derived(elapsedMs > 0 && search?.nodes ? Math.round(search.nodes * 1000 / elapsedMs) : 0);
  let candidates = $derived((search?.root_moves || []).slice(0, Number(lineCount) || 1));
  let line = $derived(principalVariation(search?.tree));

  // Distinct two-step routes may share the engine's abbreviated label.
  function routeKey(candidate) {
    return candidate.mv ? route(candidate.mv) : candidate.label;
  }

  $effect(() => {
    if (!search) {
      pinned = null;
      hovering = null;
    }
    const index = hovering ?? candidates.findIndex(c => routeKey(c) === pinned);
    candidateIndex = candidates[index] ? index : null;
  });

  function principalVariation(tree) {
    const labels = [];
    let node = tree;
    while (node?.children?.length && labels.length < 8) {
      node = node.children.find(child => child.best) || node.children[0];
      labels.push(node.label);
    }
    return labels;
  }

  function route(mv) {
    const path = [[mv.from_file, mv.from_rank]];
    if (mv.via_file != null) path.push([mv.via_file, mv.via_rank]);
    path.push([mv.to_file, mv.to_rank]);
    return moveText({ path, promoted: mv.promoted });
  }
</script>

<section class="panel analysis-panel" aria-label="Engine analysis">
  <header>
    <div class="evaluation" class:white={score < 0} title="Current position · B+ favors Black, W+ favors White">
      {formatScore(score)}
    </div>
    <div class="engine" title={status}>
      <strong>Engine analysis</strong>
      <span title={model}>{model}</span>
    </div>
    <button type="button" class:stop={active} onclick={active ? onStop : onStart}>
      <span aria-hidden="true">{active ? '■' : '▶'}</span> {active ? 'Stop' : 'Start'}
    </button>
  </header>

  {#if search}
    <div class="stats">
      <span>Depth <b>{search.depth}</b></span>
      <span title={search.nodes.toLocaleString() + ' nodes'}><b>{compact.format(search.nodes)}</b> nodes</span>
      <span title={nps.toLocaleString() + ' nodes per second'}><b>{compact.format(nps)}</b> n/s</span>
      {#if elapsedMs < 1000}
        <span><b>{elapsedMs}</b> ms</span>
      {:else}
        <span><b>{(elapsedMs / 1000).toFixed(1)}</b> s</span>
      {/if}
    </div>
    {#each candidates as candidate, i}
      {@const mv = candidate.mv}
      {@const piece = mv && pieces.find(p => p.file === mv.from_file && p.rank === mv.from_rank)}
      {@const value = absoluteScore(candidate.score, search.side)}
      <button type="button" class="candidate" class:best={candidate.best}
        class:preview={i === candidateIndex} aria-pressed={pinned === routeKey(candidate)}
        title={candidate.label + ' · Click to isolate this arrow'}
        onpointerenter={(e) => { if (e.pointerType === 'mouse') hovering = i; }}
        onpointerleave={() => hovering = null}
        onclick={() => pinned = routeKey(candidate) === pinned ? null : routeKey(candidate)}>
        <span class="rank">{i + 1}</span>
        <PieceName {kanji} type={piece?.piece_type} />
        <span class="route" class:wide={!piece}>{mv && piece ? route(mv) : candidate.label}</span>
        <b class:white={value < 0}>{formatScore(value)}</b>
      </button>
    {:else}
      {#if search.best_move}<p>Best move <b>{search.best_move}</b></p>{/if}
    {/each}
    {#if line.length > 1 || (line.length && line[0] !== candidates[0]?.label)}
      <div class="pv" title="Principal variation">
        <b>Best line</b>
        <code>{line.join('  ·  ')}</code>
      </div>
    {/if}
  {/if}

  <details>
    <summary>Engine settings <span>Depth {maxDepth} · {lineCount} {Number(lineCount) === 1 ? 'line' : 'lines'} · {cpuPercent}% CPU</span></summary>
    <label>Model
      <select bind:value={model} onchange={onRestart}>
        {#each models as item}<option value={item}>{item}</option>{/each}
      </select>
    </label>
    <label>CPU budget
      <input type="range" min="10" max="100" step="10" bind:value={cpuPercent} onchange={onRestart} />
      <output>{cpuPercent}%</output>
    </label>
    <div class="fields">
      <label>Max depth <input type="number" min="1" max="64" bind:value={maxDepth} onchange={onRestart} /></label>
      <label>Q-depth <input type="number" min="0" max="8" bind:value={qDepth} onchange={onRestart} /></label>
      <label>Lines <input type="number" min="1" max="5" bind:value={lineCount} /></label>
    </div>
  </details>
  {#if status !== 'Ready'}
    <p class:live={active} role="status">{status}</p>
  {/if}
</section>

<style>
  .analysis-panel { padding: 0; border-radius: 7px; overflow: hidden; background: #fffdf8; color: #2a3932; font-variant-numeric: tabular-nums; }
  header, .stats, .pv, label, .fields { display: flex; align-items: center; gap: .6rem; }
  header { background: #252f2b; color: #fffdf8; padding: .65rem .75rem; }
  .engine { flex: 1; min-width: 0; font-size: .9rem; }
  .engine span { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; margin-top: .13rem; font-size: .72rem; color: #bfcdc4; }
  .evaluation { min-width: 4.5rem; text-align: center; background: #e0f3e7; color: #225740; border-radius: 4px; padding: .45rem .35rem; font: bold 1.04rem ui-monospace, monospace; }
  .evaluation.white { background: #f8e5d9; }
  header button { border: 0; border-radius: 5px; padding: .48rem .7rem; background: #227958; color: white; font-size: .8rem; font-weight: 650; }
  header button.stop { background: #a6493f; }
  .stats, .fields { justify-content: space-between; flex-wrap: wrap; }
  .stats, .pv, p, details { margin: 0; padding: .55rem .75rem; font-size: .74rem; border-top: 1px solid #dedacf; }
  .candidate {
    display: grid; width: 100%; align-items: center; gap: .55rem; font-size: .8rem;
    grid-template-columns: 1.25rem minmax(3rem, 1fr) minmax(0, auto) auto;
    padding: .47rem .75rem; border: 0; border-top: 1px solid #e9e6db;
    background: transparent; color: inherit; text-align: left;
  }
  .best { background: #edf5ee; }
  .candidate.preview { background: #daebde; }
  .rank { border-radius: 50%; background: #dedfd5; text-align: center; padding: .12rem; font-size: .73rem; }
  .best .rank { background: #2f6753; color: white; }
  .route, .candidate b, code { font: .78rem ui-monospace, monospace; }
  .route { overflow-wrap: anywhere; }
  .wide { grid-column: 2 / 4; }
  .candidate b { font-weight: bold; color: #216548; }
  .evaluation.white, .candidate b.white { color: #973e26; }
  .pv { white-space: nowrap; }
  code { overflow-x: auto; padding: .15rem 0; }
  details { background: #f6f4ed; }
  summary { cursor: pointer; font-weight: 600; }
  summary span { float: right; color: #68685e; font-weight: 400; }
  label { margin-top: .7rem; flex-wrap: wrap; gap: .35rem; }
  select, input[type=range] { flex: 1; min-width: 0; accent-color: #2f6753; }
  input[type=number] { width: 3.1rem; }
  p { color: #676457; overflow-wrap: anywhere; }
  .live { color: #267451; }
</style>
