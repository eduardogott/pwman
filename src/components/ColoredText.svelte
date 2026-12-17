<script lang="ts">
  import { charClass } from "../lib/format";

  let { text }: { text: string } = $props();

  // Group consecutive characters of the same class to keep the DOM small.
  const runs = $derived.by(() => {
    const out: { cls: string; text: string }[] = [];
    for (const ch of text) {
      const c = charClass(ch);
      const cls = c === "digit" || c === "symbol" ? c : "";
      const last = out[out.length - 1];
      if (last && last.cls === cls) last.text += ch;
      else out.push({ cls, text: ch });
    }
    return out;
  });
</script>

<span class="mono colored">{#each runs as r, i (i)}<span class={r.cls}>{r.text}</span>{/each}</span>

<style>
  .colored {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
