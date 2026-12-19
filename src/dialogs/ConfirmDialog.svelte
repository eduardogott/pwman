<script lang="ts">
  import Modal from "../components/Modal.svelte";
  import { t } from "../lib/i18n.svelte";

  let {
    title,
    message,
    confirmLabel = t("OK"),
    cancelLabel = t("Cancel"),
    danger = false,
    close,
  }: {
    title: string;
    message: string;
    confirmLabel?: string;
    cancelLabel?: string;
    danger?: boolean;
    close: (value: boolean) => void;
  } = $props();
</script>

<Modal {title} width={440} onclose={() => close(false)}>
  <p class="message">{message}</p>
  {#snippet footer()}
    <button class="btn" onclick={() => close(false)}>{cancelLabel}</button>
    <button class="btn" class:danger class:primary={!danger} data-autofocus onclick={() => close(true)}>{confirmLabel}</button>
  {/snippet}
</Modal>

<style>
  .message {
    white-space: pre-line;
    line-height: 1.55;
  }
</style>
