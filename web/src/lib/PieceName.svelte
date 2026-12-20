<script>
  import { pieceName } from './board.js';

  let { type, kanji } = $props();
  let name = $derived(pieceName(type, kanji));
</script>

{#if type}
  <span title={name.title} lang={name.lang} aria-label={name.title}>{name.text}</span>
{/if}

<style>
  span { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 600; }
  span[lang='ja'] { font: 1.125rem/1 Taikyoku, serif; }
</style>
