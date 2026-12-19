<script lang="ts">
  import Modal from "../components/Modal.svelte";
  import { t } from "../lib/i18n.svelte";
  import Icon from "../components/Icon.svelte";
  import type { QrMatrix } from "../lib/types";

  let { qr, title, close }: { qr: QrMatrix; title: string; close: () => void } = $props();

  const QUIET = 4;

  /** One SVG path with a 1x1 square per dark module. */
  const path = $derived.by(() => {
    const parts: string[] = [];
    for (let i = 0; i < qr.modules.length; i++) {
      if (qr.modules[i] === "1") parts.push(`M${(i % qr.size) + QUIET} ${Math.floor(i / qr.size) + QUIET}h1v1h-1z`);
    }
    return parts.join("");
  });
  const side = $derived(qr.size + 2 * QUIET);
</script>

<Modal title={t("Join “{network}”", { network: title })} width={420} onclose={close} closeOnBackdrop>
  <div class="qr-wrap">
    <svg class="qr" viewBox="0 0 {side} {side}" role="img" aria-label={t("QR code to join the Wi-Fi network")} shape-rendering="crispEdges">
      <rect width={side} height={side} fill="#fff" />
      <path d={path} fill="#000" />
    </svg>
  </div>
  <p class="hint">
    {t("Point a phone's camera at the code to join the network.")} <Icon name="alert" size={13} />
    {t("The code contains the Wi-Fi password: anyone who scans it can join.")}
  </p>
  {#snippet footer()}
    <button class="btn primary" data-autofocus onclick={close}>{t("Done")}</button>
  {/snippet}
</Modal>

<style>
  .qr-wrap {
    display: flex;
    justify-content: center;
    padding: 4px 0 12px;
  }

  .qr {
    width: 280px;
    height: 280px;
    border-radius: 8px;
    box-shadow: 0 0 0 1px var(--border);
  }

  .hint {
    text-align: center;
  }

  .hint :global(svg) {
    vertical-align: -2px;
    color: var(--strength-fair);
  }
</style>
