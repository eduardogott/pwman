<script lang="ts">
  import Modal from "../components/Modal.svelte";
  import { t } from "../lib/i18n.svelte";

  let {
    title,
    label,
    value = "",
    placeholder = "",
    confirmLabel = t("OK"),
    close,
  }: {
    title: string;
    label: string;
    value?: string;
    placeholder?: string;
    confirmLabel?: string;
    close: (value: string | null) => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let text = $state(value);

  function submit(e: Event) {
    e.preventDefault();
    if (text.trim()) close(text);
  }
</script>

<Modal {title} width={420} onclose={() => close(null)}>
  <form id="prompt-form" onsubmit={submit}>
    <label class="field-label" for="prompt-input">{label}</label>
    <input id="prompt-input" class="input" bind:value={text} {placeholder} spellcheck="false" data-autofocus />
  </form>
  {#snippet footer()}
    <button class="btn" onclick={() => close(null)}>{t("Cancel")}</button>
    <button class="btn primary" type="submit" form="prompt-form" disabled={!text.trim()}>{confirmLabel}</button>
  {/snippet}
</Modal>
