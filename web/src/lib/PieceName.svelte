<script>
  let { type } = $props();
  // The kanji board build provides the inscriptions and its Japanese font.
  // The standard board also has unambiguous full engine names.
  const faces = import.meta.glob('./pieceFaces.js', { eager: true, import: 'pieceFaces' })['./pieceFaces.js'];
  let name = $derived(type?.replace(/([a-z])([A-Z])/g, '$1 $2'));
  let face = $derived(faces?.[type]?.[0]);
</script>

{#if name}
  <span title={name} lang={face ? 'ja' : 'en'} aria-label={name}>{face || name}</span>
{/if}

<style>
  span { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 600; }
  span[lang='ja'] { font: 1.125rem/1 Taikyoku, serif; }
</style>
