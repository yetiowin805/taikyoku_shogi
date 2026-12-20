<script>
  /**
   * Canvas board: shogi-style coords (file 1 rightmost, rank 1 top).
   * Props use the same numbering as the Rust API.
   *
   * Squares and pieces sit on the base canvas. Arrows sit on an overlay so
   * analysis updates do not repaint every piece.
   */
  import { onMount, tick } from 'svelte';
  import { devicePixelRatio } from 'svelte/reactivity/window';
  import { pieceFaces } from './pieceFaces.js';
  import {
    CELL, N, SIZE, drawGrid, drawLabel, drawPiece, englishName, latinLabel, squareAt, squareCenter,
  } from './board.js';

  let {
    pieces = [],
    selected = null,
    highlights = [],
    arrows = [],
    choice = null,
    onCellClick = () => {},
    kanji = $bindable(false),
  } = $props();

  let base;
  let overlay;
  let viewport;
  let hover = $state(null);
  let zoom = $state(1);
  let preferKanji = true;
  let fontReady = $state(false);
  // Match the screen pixel grid, with a cap for large zooms on HiDPI displays.
  let displayWidth = $state(SIZE);
  let pixels = $derived(Math.min(3200, Math.round(displayWidth * devicePixelRatio.current)));
  let resolution = $derived(pixels / SIZE);

  onMount(() => {
    try {
      preferKanji = localStorage.getItem('taikyoku.pieces') !== 'latin';
    } catch {
      // Storage may be disabled.
    }
    if (!document.fonts) return;
    document.fonts.load('20px Taikyoku').then(
      (faces) => {
        fontReady = faces.length > 0;
        kanji = preferKanji && fontReady;
      },
      () => { fontReady = false; },
    );
  });

  function setLabels(japanese) {
    preferKanji = japanese;
    kanji = preferKanji && fontReady;
    try {
      localStorage.setItem('taikyoku.pieces', japanese ? 'kanji' : 'latin');
    } catch {
      // The preference still applies for this session.
    }
  }

  // Pointer movement should only update the readout, even with 804 pieces.
  const index = ({ file, rank }) => (rank - 1) * N + file - 1;
  const onBoard = ({ file, rank }) => file >= 1 && file <= N && rank >= 1 && rank <= N;
  let occupied = $derived.by(() => {
    const cells = new Array(N * N);
    for (const piece of pieces) {
      if (onBoard(piece)) cells[index(piece)] = piece;
    }
    return cells;
  });

  let active = $derived(selected && occupied[index(selected)]);
  let inspected = $derived((hover && occupied[index(hover)]) || active);
  let faces = $derived(pieceFaces[inspected?.piece_type]);

  async function setZoom(next) {
    const { scrollLeft, scrollTop, clientWidth, clientHeight } = viewport;
    const center = selected && squareCenter(selected.file, selected.rank);
    const x = center ? center.x / SIZE : (scrollLeft + clientWidth / 2) / base.clientWidth;
    const y = center ? center.y / SIZE : (scrollTop + clientHeight / 2) / base.clientHeight;
    zoom = next;
    hover = null;
    await tick();
    viewport.scrollLeft = x * base.clientWidth - viewport.clientWidth / 2;
    viewport.scrollTop = y * base.clientHeight - viewport.clientHeight / 2;
  }

  function drawSegment(ctx, arrow, fromFile, fromRank, toFile, toRank, index) {
    const from = squareCenter(fromFile, fromRank);
    const to = squareCenter(toFile, toRank);
    const dx = to.x - from.x;
    const dy = to.y - from.y;
    const length = Math.hypot(dx, dy);
    if (length < 1) return;
    const ux = dx / length;
    const uy = dy / length;
    const head = arrow.best ? 10 : 8;
    const width = arrow.best ? 5 : 3;
    const color = arrow.best ? '#18a36b' : '#3578c5';

    ctx.save();
    ctx.globalAlpha = arrow.best ? 0.9 : Math.max(0.38, 0.7 - index * 0.1);
    ctx.strokeStyle = color;
    ctx.fillStyle = color;
    ctx.lineWidth = width;
    ctx.lineCap = 'round';
    ctx.beginPath();
    ctx.moveTo(from.x + ux * 4, from.y + uy * 4);
    ctx.lineTo(to.x - ux * (head * 0.65), to.y - uy * (head * 0.65));
    ctx.stroke();

    const baseX = to.x - ux * head;
    const baseY = to.y - uy * head;
    const px = -uy;
    const py = ux;
    ctx.beginPath();
    ctx.moveTo(to.x, to.y);
    ctx.lineTo(baseX + px * head * 0.55, baseY + py * head * 0.55);
    ctx.lineTo(baseX - px * head * 0.55, baseY - py * head * 0.55);
    ctx.closePath();
    ctx.fill();

    ctx.beginPath();
    ctx.arc(from.x, from.y, width * 0.8, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
  }

  function drawArrow(ctx, arrow, index) {
    if (arrow.via_file != null && arrow.via_rank != null) {
      drawSegment(
        ctx,
        arrow,
        arrow.from_file,
        arrow.from_rank,
        arrow.via_file,
        arrow.via_rank,
        index,
      );
      drawSegment(
        ctx,
        arrow,
        arrow.via_file,
        arrow.via_rank,
        arrow.to_file,
        arrow.to_rank,
        index,
      );
      return;
    }
    drawSegment(
      ctx,
      arrow,
      arrow.from_file,
      arrow.from_rank,
      arrow.to_file,
      arrow.to_rank,
      index,
    );
  }

  function drawChoice(ctx) {
    if (!choice) return;
    const labels = kanji && pieceFaces[choice.pieceType];
    const plainInk = !labels && choice.color === 'White' ? '#b22017' : '#211810';
    const cells = [
      [choice.file, choice.rank, true],
      [choice.popFile, choice.popRank, false],
    ];
    for (const [file, rank, promote] of cells) {
      if (!onBoard({ file, rank })) continue;
      const { x, y } = squareCenter(file, rank);
      ctx.save();
      ctx.translate(x, y);
      ctx.fillStyle = promote ? '#205748' : '#fff9e8';
      ctx.strokeStyle = '#205748';
      ctx.lineWidth = 2;
      ctx.fillRect(-CELL / 2, -CELL / 2, CELL, CELL);
      ctx.strokeRect(-CELL / 2 + 1, -CELL / 2 + 1, CELL - 2, CELL - 2);
      drawLabel(
        ctx,
        labels && labels[promote ? 1 : 0],
        promote ? choice.promotionSymbol : choice.symbol,
        promote ? '#fff9e8' : plainInk,
      );
      ctx.restore();
    }
  }

  function drawBase() {
    if (!base) return;
    const ctx = base.getContext('2d');
    ctx.setTransform(resolution, 0, 0, resolution, 0, 0);
    drawGrid(ctx, kanji);
    if (selected && onBoard(selected)) {
      const { x, y } = squareCenter(selected.file, selected.rank);
      ctx.fillStyle = '#20745f';
      ctx.fillRect(x - CELL / 2, y - CELL / 2, CELL, CELL);
    }
    for (const piece of occupied) {
      if (piece) drawPiece(ctx, piece, kanji, piece === active);
    }
    for (const mark of highlights) {
      if (!onBoard(mark)) continue;
      const { x, y } = squareCenter(mark.file, mark.rank);
      if (mark.stop || mark.capture) {
        ctx.lineWidth = 3;
        ctx.strokeStyle = mark.stop ? '#009455' : '#c43a20';
        ctx.strokeRect(x - CELL / 2 + 1, y - CELL / 2 + 1, CELL - 2, CELL - 2);
      } else {
        ctx.fillStyle = '#2368a2';
        ctx.beginPath();
        ctx.arc(x, y, 5.5, 0, 2 * Math.PI);
        ctx.fill();
      }
    }
  }

  function drawArrows() {
    if (!overlay) return;
    const ctx = overlay.getContext('2d');
    ctx.setTransform(resolution, 0, 0, resolution, 0, 0);
    ctx.clearRect(0, 0, SIZE, SIZE);
    [...arrows]
      .sort((a, b) => Number(a.best) - Number(b.best))
      .forEach((arrow, index) => drawArrow(ctx, arrow, index));
    drawChoice(ctx);
  }

  $effect(drawBase);
  $effect(drawArrows);

  function pointerSquare(ev) {
    return squareAt(overlay.getBoundingClientRect(), ev.clientX, ev.clientY);
  }

  function handleClick(ev) {
    const cell = pointerSquare(ev);
    if (!cell) return;
    hover = cell;
    onCellClick(cell);
  }
</script>

<div class="board">
  <div class="board-tools">
    <div class="details">
      {#if choice}
        <strong>Promote?</strong>
        {#if kanji && pieceFaces[choice.pieceType]?.[1]}
          <span class="inscription" lang="ja">{pieceFaces[choice.pieceType].join(' → ')}</span>
        {:else}
          <span>{choice.symbol} → {choice.promotionSymbol}</span>
        {/if}
      {:else if inspected}
        {#if fontReady && faces}
          <span class="inscription" lang="ja" class:promoted={inspected.promoted}>{faces[0]}</span>
        {/if}
        <strong>{englishName(inspected.piece_type)}</strong>
        <span>{latinLabel(inspected)} · {inspected.color} · {inspected.file},{inspected.rank}</span>
      {:else}
        <span class="legend">Black</span>
        <span class="legend down">White</span>
        {#if kanji}<span class="promoted">Promoted</span>{/if}
      {/if}
    </div>
    <div class="controls">
      <div class="group">
        <button
          disabled={!fontReady}
          title={fontReady ? 'Japanese inscriptions' : 'The Japanese font is unavailable'}
          aria-pressed={kanji}
          onclick={() => setLabels(true)}>Kanji</button
        >
        <button aria-pressed={!kanji} onclick={() => setLabels(false)}>ABC</button>
      </div>
      <div class="group">
        <button aria-label="Zoom out" disabled={zoom === 1} onclick={() => setZoom(zoom - 0.5)}>−</button>
        <button class="reset" title="Fit board" onclick={() => setZoom(1)}>
          {zoom === 1 ? 'Fit' : `${zoom * 100}%`}
        </button>
        <button aria-label="Zoom in" disabled={zoom === 4} onclick={() => setZoom(zoom + 0.5)}>+</button>
      </div>
    </div>
  </div>
  <div class="viewport" bind:this={viewport} onscroll={() => hover = null}>
    <div class="board-stack" bind:clientWidth={displayWidth} style:width="{zoom * 100}%">
      <canvas bind:this={base} width={pixels} height={pixels}></canvas>
      <canvas
        bind:this={overlay}
        width={pixels}
        height={pixels}
        aria-label="Taikyoku shogi board"
        onpointermove={(ev) => hover = pointerSquare(ev)}
        onpointerleave={() => hover = null}
        onclick={handleClick}
      ></canvas>
    </div>
  </div>
</div>

<style>
  @font-face {
    font-family: Taikyoku;
    src: url('/fonts/taikyoku.woff2') format('woff2');
    font-display: swap;
  }

  .board {
    container-type: inline-size;
    align-self: center;
    width: min(100%, clamp(760px, 100dvh - 136px, 1120px));
  }

  .board-tools, .details, .controls, .group {
    display: flex;
    align-items: center;
  }

  .board-tools {
    justify-content: space-between;
    gap: 0.5rem;
    margin-bottom: 0.5rem;
    color: #55452e;
    font-size: 0.84rem;
    position: sticky;
    top: 0;
    background: #f7f4ec;
    z-index: 1;
  }

  .details, .controls {
    gap: 0.75rem;
  }

  .details {
    min-height: 2rem;
    font-variant-numeric: tabular-nums;
  }

  .details strong { color: #211810; }
  .inscription { font: 22px/1 Taikyoku, serif; white-space: nowrap; }
  .promoted { color: #b22017; }

  .legend::before {
    display: inline-block;
    content: '';
    width: 0.8rem;
    height: 0.9rem;
    margin-right: 0.3rem;
    vertical-align: -0.1rem;
    background: #352818;
    clip-path: polygon(50% 0, 90% 15%, 100% 100%, 0 100%, 10% 15%);
  }

  .down::before { transform: rotate(180deg); }

  .group {
    border: 1px solid #b9ad95;
    border-radius: 5px;
    overflow: hidden;
  }

  button {
    background: #fffdf7;
    color: #493d2b;
    height: 1.85rem;
    min-width: 2rem;
    padding: 0 0.6rem;
    border: 0;
    font-weight: 600;
  }

  button + button { border-left: 1px solid #c9c2b0; }
  button:enabled:hover { background: #eee7d7; }
  button[aria-pressed='true'], button[aria-pressed='true']:hover {
    background: #2f5d50;
    color: white;
  }

  button:disabled { cursor: default; color: #978d7b; }
  button:focus-visible { outline-offset: -3px; }
  .reset { min-width: 3.8rem; font-variant-numeric: tabular-nums; }

  @container (max-width: 640px) {
    .board-tools { flex-direction: column-reverse; }
    .details { gap: 0.4rem; font-size: 0.75rem; }
    .inscription { font-size: 18px; }
  }

  .viewport {
    aspect-ratio: 1;
    overflow: auto;
    scrollbar-color: #a7804e #f0d7af;
    scrollbar-width: thin;
    border: 1px solid #987047;
  }

  .board-stack {
    position: relative;
  }

  canvas {
    display: block;
    width: 100%;
    height: auto;
  }

  canvas:last-child {
    position: absolute;
    inset: 0;
    height: 100%;
    cursor: pointer;
  }
</style>
