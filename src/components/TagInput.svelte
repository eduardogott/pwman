<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import Icon from "./Icon.svelte";

  let {
    tags = $bindable([]),
    suggestions = [],
    id = undefined,
  }: { tags?: string[]; suggestions?: string[]; id?: string } = $props();

  let text = $state("");
  const listId = `tags-${Math.random().toString(36).slice(2)}`;
  const available = $derived(suggestions.filter((s) => !tags.some((t) => t.toLowerCase() === s.toLowerCase())));

  function add(raw: string) {
    let next = [...tags];
    for (const part of raw.split(/[,;]/)) {
      const t = part.trim().replace(/^#+/, "").replace(/\s+/g, " ");
      if (t && !next.some((x) => x.toLowerCase() === t.toLowerCase())) next = [...next, t];
    }
    tags = next;
    text = "";
  }

  function remove(i: number) {
    tags = tags.filter((_, j) => j !== i);
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Enter" || e.key === "," || e.key === ";") {
      if (text.trim()) {
        e.preventDefault();
        e.stopPropagation();
        add(text);
      } else if (e.key !== "Enter") {
        e.preventDefault();
      }
    } else if (e.key === "Backspace" && !text && tags.length) {
      remove(tags.length - 1);
    }
  }
</script>

<div class="tags input">
  {#each tags as tag, i (tag)}
    <span class="tag">
      {tag}
      <button type="button" tabindex="-1" title={t("Remove {tag}", { tag })} onclick={() => remove(i)}><Icon name="x" size={12} stroke={2.4} /></button>
    </span>
  {/each}
  <input
    {id}
    bind:value={text}
    list={listId}
    placeholder={tags.length ? "" : t("Add tags…")}
    spellcheck="false"
    {onkeydown}
    oninput={(e) => {
      // Picking a suggestion from the list adds it right away.
      const v = (e.currentTarget as HTMLInputElement).value;
      const picked = !(e instanceof InputEvent) || e.inputType === "insertReplacementText";
      if (picked && available.includes(v)) add(v);
    }}
    onblur={() => text.trim() && add(text)}
  />
  <datalist id={listId}>
    {#each available as s (s)}<option value={s}></option>{/each}
  </datalist>
</div>

<style>
  .tags {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
    padding: 4px 6px;
    cursor: text;
  }

  .tag {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    height: 24px;
    padding: 0 4px 0 9px;
    border-radius: 12px;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 12.5px;
    font-weight: 550;
  }

  .tag button {
    display: flex;
    padding: 3px;
    border: none;
    border-radius: 50%;
    background: none;
    color: inherit;
    cursor: pointer;
  }

  .tag button:hover {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
  }

  input {
    flex: 1;
    min-width: 80px;
    height: 26px;
    border: none;
    background: transparent;
    outline: none;
  }
</style>
