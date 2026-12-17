<script lang="ts">
  // The printable emergency sheet. It is invisible on screen and is the only thing printed
  // (see the @media print rules in app.css). Printed from File → Print emergency sheet, from
  // Settings, and right after a recovery key is shown (then with the key filled in).
  import { formatDate } from "../lib/format";
  import type { PrintSheet } from "../lib/ui.svelte";
  import { ui } from "../lib/ui.svelte";
  import Logo from "./Logo.svelte";

  let { sheet }: { sheet: PrintSheet } = $props();

  const path = $derived(ui.view?.path ?? ui.info?.vault_path ?? "");
  const sep = $derived(path.includes("\\") ? "\\" : "/");
  const backups = $derived(ui.view?.backup.backups_dir || (path ? path.slice(0, path.lastIndexOf(sep) + 1) + "backups" : ""));
  const name = $derived(ui.view?.name ?? ui.info?.vault_name ?? "");
  const groups = $derived(sheet.recoveryKey?.split("-") ?? Array.from({ length: 8 }, () => ""));
  const today = formatDate(new Date().toISOString());
</script>

<div class="print-sheet" aria-hidden="true">
  <header>
    <Logo size={34} />
    <div>
      <h1>PwMan emergency sheet</h1>
      <p>Vault “{name}” · printed {today}</p>
    </div>
  </header>

  <p class="lead">
    Keep this page somewhere safe and private (a locked drawer, a safe, with your important papers). With it, you or
    someone you trust can get back into your passwords if you forget your master password or this computer breaks.
  </p>

  <section>
    <h2>1. Recovery key</h2>
    <p>Unlocks the vault when the master password is forgotten. Click <em>Forgot your master password?</em> on the lock screen and type it in.</p>
    <div class="key" class:blank={!sheet.recoveryKey}>
      {#each groups as g, i (i)}<span>{g}</span>{/each}
    </div>
    {#if !sheet.recoveryKey}
      <p class="small">
        The recovery key is shown only once, when it is created. Copy it into the boxes above by hand, or create a new
        one (Tools → Create new recovery key…) and print this sheet from there.
      </p>
    {/if}
  </section>

  <section>
    <h2>2. Master password (optional)</h2>
    <p class="small">Write it here only if this sheet is kept as safely as the vault itself. Anyone holding both can open your vault.</p>
    <div class="line"></div>
  </section>

  <section>
    <h2>3. Where the vault is</h2>
    <dl>
      <dt>Vault file</dt>
      <dd class="mono">{path}</dd>
      <dt>Automatic backups</dt>
      <dd class="mono">{backups}</dd>
      <dt>Other copies</dt>
      <dd><div class="line short"></div><span class="small">(e.g. “USB stick in the desk drawer”)</span></dd>
    </dl>
  </section>

  <section>
    <h2>4. If this computer is lost or broken</h2>
    <ol>
      <li>Install PwMan on another Windows computer (github.com/eduardogott/pwman, Releases).</li>
      <li>Copy a backup of the vault (a <span class="mono">.pwm</span> file) onto it: from your USB stick, another drive, or the old computer's backups folder.</li>
      <li>Open PwMan, choose <em>Open vault…</em> and pick the file.</li>
      <li>Unlock it with your master password, or with the recovery key above.</li>
    </ol>
    <p class="small">The vault file is encrypted. Without the master password or the recovery key nobody can read it - not even PwMan's authors.</p>
  </section>
</div>

<style>
  .print-sheet {
    display: none;
    color: #000;
    background: #fff;
    font-size: 11pt;
    line-height: 1.45;
  }

  header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-bottom: 10px;
    border-bottom: 2px solid #000;
  }

  h1 {
    font-size: 19pt;
    font-weight: 700;
  }

  header p {
    color: #333;
  }

  .lead {
    margin: 12px 0 6px;
  }

  section {
    margin-top: 14px;
    break-inside: avoid;
  }

  h2 {
    margin-bottom: 4px;
    font-size: 13pt;
    font-weight: 700;
  }

  .key {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
    margin: 10px 0 6px;
    font-family: var(--mono);
    font-size: 17pt;
    font-weight: 600;
    letter-spacing: 0.1em;
    text-align: center;
  }

  .key span {
    min-height: 1.9em;
    padding: 6px 0;
    border: 1.5px solid #000;
    border-radius: 4px;
  }

  .line {
    height: 1.9em;
    border-bottom: 1.5px solid #000;
  }

  .line.short {
    display: inline-block;
    width: 60%;
    margin-right: 8px;
    height: 1.4em;
  }

  dl {
    display: grid;
    grid-template-columns: 140px 1fr;
    gap: 6px 12px;
    margin-top: 6px;
  }

  dt {
    font-weight: 600;
  }

  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .mono {
    font-family: var(--mono);
    font-size: 9.5pt;
  }

  ol {
    margin: 6px 0 6px 20px;
  }

  li + li {
    margin-top: 3px;
  }

  .small {
    color: #333;
    font-size: 9.5pt;
  }
</style>
