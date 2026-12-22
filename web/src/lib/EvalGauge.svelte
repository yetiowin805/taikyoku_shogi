<script>
  import { formatScore, SCORE_LIMIT } from './review.js';

  let { reading } = $props();
  let black = $derived(50 + 50 * Math.max(-1, Math.min(1, reading.score / SCORE_LIMIT)));
  let label = $derived(reading.source + ' · ' + formatScore(reading.score) + ' · Scale ±' + SCORE_LIMIT);
</script>

<div class="gauge" role="img" aria-label={label} title={label}>
  <div class="black" style:height="{black}%"></div>
  <strong class:white={reading.score < 0}>{formatScore(reading.score)}</strong>
</div>

<style>
  .gauge {
    position: absolute;
    inset: .5rem .45rem .5rem auto;
    width: 1.2rem;
    border: 1px solid #b7b3a8;
    border-radius: 5px;
    overflow: hidden;
    background: #fffef8;
  }
  .black { position: absolute; inset: auto 0 0; background: #27342f; }
  .gauge::after {
    content: '';
    position: absolute;
    inset: 50% 0 auto;
    height: 2px;
    background: #ce9544;
  }
  strong {
    position: absolute;
    bottom: .5rem;
    width: 100%;
    color: white;
    writing-mode: vertical-rl;
    transform: rotate(180deg);
    font: bold .76rem/1.08rem ui-monospace, monospace;
  }
  .white { bottom: auto; top: .5rem; color: #27342f; }
  @media (prefers-reduced-motion: no-preference) { .black { transition: height 180ms ease; } }
  @media (max-width: 900px) { .gauge { display: none; } }
</style>
