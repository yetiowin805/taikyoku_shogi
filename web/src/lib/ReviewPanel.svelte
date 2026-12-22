<script>
  import EvalSparkline from './EvalSparkline.svelte';
  import PieceName from './PieceName.svelte';
  import { formatScore, moveText, reviewKey, visibleRows } from './review.js';

  let {
    kanji = false,
    rows, series, cursor, length, busy, onGoto, onBack, onForward, onReplay,
    replaying = $bindable(false),
  } = $props();

  const rowHeight = 34;
  let viewport = $state();
  let top = $state(0);
  let height = $state(238);
  let preview = $state(null);
  let jump = $state(0);
  let visible = $derived(visibleRows(length, top, height, rowHeight));
  let selected = $derived(preview ?? cursor);
  let detail = $derived(rows[selected - 1]);
  let incomplete = $derived(rows.includes(undefined));
  let scores = $derived(new Map(series?.points?.map(p => [p.ply, p])));

  $effect(() => {
    jump = cursor;
    preview = null;
    if (viewport) {
      // Keep the active row in view without scrolling the page or board.
      viewport.scrollTop = Math.max(0, cursor * rowHeight - (height - rowHeight) / 2);
      top = viewport.scrollTop;
    }
  });

  $effect(() => {
    if (!replaying) return;
    if (busy || cursor >= length) {
      replaying = false;
      return;
    }
    // Only schedule the next step after the previous position has arrived.
    const timer = setTimeout(async () => {
      if (!await onForward()) replaying = false;
    }, 900);
    return () => clearTimeout(timer);
  });

  function navigate(ply) {
    replaying = false;
    preview = null;
    if (busy || !Number.isInteger(ply) || ply < 0 || ply > length || ply === cursor) return;
    if (ply === cursor - 1) return onBack();
    if (ply === cursor + 1) return onForward();
    return onGoto(ply);
  }

  function handleKey(event) {
    const ply = reviewKey(event, cursor, length);
    if (ply == null || busy) return;
    event.preventDefault();
    navigate(ply);
  }
</script>

<svelte:window onkeydown={handleKey} />

<section class="panel review" aria-label="Move record">
  <header>
    <h3>Move record</h3>
    {#if length}
      <form onsubmit={(event) => { event.preventDefault(); navigate(jump); }}>
        <label for="jump">Ply</label>
        <input id="jump" aria-label="Jump to ply" type="number" min="0" max={length} required bind:value={jump} />
        <span>/ {length}</span>
        <button aria-label="Go to ply" title="Go to ply" disabled={busy}>
          <svg viewBox="0 0 24 24"><path d="M4 12h16m-6-6 6 6-6 6" /></svg>
        </button>
      </form>
    {:else}
      <span>0 moves</span>
    {/if}
  </header>

  {#if length}
    {#if incomplete}
      <p>Only visited moves have labels. Restart with the updated server to see the full record.</p>
    {/if}
    <div class="record" role="group" aria-label="Moves" bind:this={viewport} bind:clientHeight={height}
      onscroll={() => { top = viewport.scrollTop; preview = null; }}
      onpointerleave={() => preview = null}>
      <div style:height="{(length + 1) * rowHeight}px">
        {#each visible as ply (ply)}
          {@const move = rows[ply - 1]}
          {@const side = move?.side ?? scores.get(ply)?.side}
          {@const score = move?.eval ?? move?.static_eval ?? scores.get(ply)?.eval}
          {@const label = moveText(move)}
          <button type="button" class="entry" class:current={ply === cursor} class:unscored={score == null}
            class:preview={ply === preview} style:height="{rowHeight}px" style:top="{ply * rowHeight}px"
            aria-current={ply === cursor ? 'step' : undefined}
            title={ply ? [side, move?.piece_type, label, move?.promoted && 'Promote'].filter(Boolean).join(' · ') : 'Initial position'}
            onpointerenter={(e) => { if (e.pointerType === 'mouse') preview = ply; }}
            onfocus={() => preview = ply} onblur={() => preview = null}
            onclick={() => navigate(ply)} disabled={busy}>
            <span class="number">{ply}</span>
            {#if ply === 0}
              <span class="initial">Initial position</span>
            {:else}
              <span class="marker" class:white={side === 'White'} class:unknown={!side}>
                <span class="sr-only">{side || ''}</span>
              </span>
              <PieceName {kanji} type={move?.piece_type} />
              <span class="route" class:long={move?.path?.length > 2} class:wide={!move?.piece_type} class:promoted={move?.promoted}>
                {move?.path?.length > 2 ? moveText(move, '→') : label || 'Jump to move'}
              </span>
            {/if}
            <span class="score" class:white-score={score < 0} class:black-score={score > 0}>
              {score != null ? formatScore(score) : ''}
            </span>
          </button>
        {/each}
      </div>
    </div>

    <div class="controls">
      <input type="range" aria-label="Scrub game" min="0" max={length} bind:value={jump}
        oninput={(e) => { preview = Number(e.currentTarget.value); replaying = false; }}
        onchange={(e) => navigate(Number(e.currentTarget.value))} disabled={busy} />
      <nav aria-label="Replay moves">
        <button title="First position (Home)" aria-label="First position" disabled={busy || !cursor} onclick={() => navigate(0)}>
          <svg viewBox="0 0 24 24"><path d="M6 5v14M18 5l-8 7 8 7" /></svg>
        </button>
        <button title="Previous move (←)" aria-label="Previous move" disabled={busy || !cursor} onclick={() => navigate(cursor - 1)}>
          <svg viewBox="0 0 24 24"><path d="M15 5l-8 7 8 7" /></svg>
        </button>
        <button class="play" title={replaying ? 'Pause replay' : 'Play moves'}
          aria-label={replaying ? 'Pause replay' : 'Play moves'} disabled={busy || cursor === length}
          onclick={() => { if (replaying) replaying = false; else onReplay(); }}>
          <svg viewBox="0 0 24 24">
            {#if replaying}<path d="M8 5v14M16 5v14" stroke-width="4" />
            {:else}<path d="M7 4v16l12-8Z" fill="currentColor" />{/if}
          </svg>
        </button>
        <button title="Next move (→)" aria-label="Next move" disabled={busy || cursor === length} onclick={() => navigate(cursor + 1)}>
          <svg viewBox="0 0 24 24"><path d="M9 5l8 7-8 7" /></svg>
        </button>
        <button title="Last position (End)" aria-label="Last position" disabled={busy || cursor === length} onclick={() => navigate(length)}>
          <svg viewBox="0 0 24 24"><path d="M18 5v14M6 5l8 7-8 7" /></svg>
        </button>
      </nav>
    </div>

    {#if series?.points?.length}
      <EvalSparkline {series} {cursor} {length} bind:preview onGoto={navigate} />
      <div class="facts">
        {#if detail && (detail.eval != null || detail.static_eval != null || detail.nodes != null)}
          <span>#{selected}</span>
          <span title="Static score before this move">Static <b>{formatScore(detail.static_eval)}</b></span>
          <span>Search <b>{formatScore(detail.eval)}</b></span>
          {#if detail.nodes != null}<span><b>{detail.nodes.toLocaleString()}</b> nodes</span>{/if}
        {:else}
          <span>Drag the graph to jump · B+ favors Black, W+ favors White</span>
        {/if}
      </div>
    {:else}
      <div class="facts">No scores for this game. Use Analysis to evaluate a position.</div>
    {/if}
  {:else}
    <p>Play a move or load a game to start reviewing.</p>
  {/if}
</section>

<style>
  .review {
    padding: 0; border-radius: 7px; overflow: hidden; background: #fffdf8;
    font-variant-numeric: tabular-nums; color: #283a33; border-color: #c9c5b6;
  }
  header, form, nav, .facts { display: flex; align-items: center; }
  header { justify-content: space-between; padding: .5rem .75rem; background: #304f45; color: white; font-size: .8rem; min-height: 44px; }
  header h3 { margin: 0; font-size: .94rem; }
  header span, label { color: #d7e4da; }
  form { gap: .4rem; }
  input[type=number] { border: 1px solid #759187; background: #244239; color: white; width: 4.1rem; padding: .2rem; border-radius: 4px; text-align: center; }
  button { border: none; background: none; color: inherit; padding: 0; }
  button:disabled { opacity: .35; cursor: default; }
  button:focus-visible { outline: 2px solid #219574; outline-offset: -2px; }
  svg { display: block; width: 19px; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .record { height: 238px; overflow-y: auto; overscroll-behavior: contain; scrollbar-color: #c2c5ba transparent; scrollbar-width: thin; }
  @media (min-height: 970px) { .record { height: 306px; } }
  @media (min-width: 901px) and (max-height: 919px) { :global(.analysis) .record { height: 170px; } }
  .record > div { position: relative; }
  .entry {
    position: absolute; width: 100%; display: grid; align-items: center; text-align: left;
    grid-template-columns: 3.1rem 12px minmax(3.35rem, 1fr) minmax(6.5rem, auto) minmax(3.6rem, auto);
    padding-right: .75rem; gap: .5rem; font-size: .8rem; border-bottom: 1px solid #edeae2;
  }
  .number { height: 100%; display: grid; place-content: center; color: #77766d; background: #f2f0e8; font-size: .74rem; }
  .initial { grid-column: 2 / 5; font-weight: 600; }
  .marker { width: 12px; height: 14px; background: #30342f; clip-path: polygon(50% 0, 91% 18%, 100% 100%, 0% 100%, 9% 18%); }
  .marker.white { transform: rotate(180deg); position: relative; }
  .marker.white::after { content: ''; position: absolute; inset: 1.5px; clip-path: inherit; background: #fffdf8; }
  .marker.unknown { opacity: 0; }
  .route, .score { font-family: ui-monospace, monospace; font-size: .81rem; }
  .route { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .route.wide { grid-column: 3 / 5; }
  .route.long { font-size: .74rem; }
  .unscored .route { grid-column: 4 / -1; }
  .unscored .route.wide { grid-column-start: 3; }
  .unscored .score { display: none; }
  .promoted { color: #ad4230; font-weight: bold; }
  .score { text-align: right; font-weight: 650; }
  .white-score { color: #9a472d; }
  .black-score { color: #216548; }
  .entry.preview, .entry:hover { background: #f1f2e7; }
  .entry.current { background: #d5eade; }
  .entry.current .number { background: #2f6753; color: #fff; font-weight: bold; }
  .controls { background: #f6f4ed; }
  input[type=range] { display: block; width: 100%; height: 13px; margin: 0; accent-color: #2f6753; cursor: pointer; }
  nav { padding: .25rem .5rem .42rem; justify-content: space-around; }
  nav button { display: grid; place-items: center; width: 18%; height: 32px; border-radius: 5px; }
  nav button:enabled:hover { background: #dfdfd1; }
  nav button.play { background: #2f6753; color: white; }
  nav button.play:enabled:hover { background: #214c3c; }
  .facts, p { margin: 0; flex-wrap: wrap; gap: .35rem; justify-content: space-between; padding: .57rem .75rem; color: #66665b; font-size: .72rem; border-top: 1px solid #e5e2d9; }
  .facts b { color: #36463e; }
  p { font-size: .83rem; padding: .85rem .75rem; }
  .sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  @media (max-width: 420px) {
    .entry { gap: .3rem; padding-right: .35rem; grid-template-columns: 2.4rem 12px minmax(3rem, 1fr) minmax(5.5rem, auto) minmax(3rem, auto); }
    .score, .route { font-size: .72rem; }
  }
</style>
