<script lang="ts">
  import { MOD } from "../lib/format";
  import Modal from "../components/Modal.svelte";

  let { close }: { close: () => void } = $props();

  const groups: [string, [string, string][]][] = [
    [
      "Entries",
      [
        [`${MOD}+N`, "New entry"],
        ["Enter / " + `${MOD}+E`, "Edit the selected entry"],
        [`${MOD}+C`, "Copy password"],
        [`${MOD}+B`, "Copy username"],
        [`${MOD}+T`, "Copy 2FA code"],
        [`${MOD}+U`, "Open website"],
        [`${MOD}+Shift+P`, "Show password in large type"],
        ["Delete", "Archive (or restore) the selected entry"],
        ["↑ / ↓", "Move through the list"],
      ],
    ],
    [
      "Vault",
      [
        [`${MOD}+F`, "Search"],
        [`${MOD}+Shift+N`, "New folder"],
        [`${MOD}+G`, "Password generator"],
        [`${MOD}+,`, "Settings"],
        [`${MOD}+P`, "Print emergency sheet"],
        [`${MOD}+L`, "Lock"],
        [`${MOD}+O`, "Open another vault"],
        [`${MOD}+Q`, "Quit"],
        ["F1", "Keyboard shortcuts"],
      ],
    ],
  ];
</script>

<Modal title="Keyboard shortcuts" width={620} onclose={close} closeOnBackdrop>
  <div class="cols">
    {#each groups as [name, items] (name)}
      <section>
        <h3>{name}</h3>
        {#each items as [keys, what] (what)}
          <div class="row">
            <span class="keys">{#each keys.split(" / ") as k, i (i)}{#if i}<span class="or">or</span>{/if}<kbd>{k}</kbd>{/each}</span>
            <span>{what}</span>
          </div>
        {/each}
      </section>
    {/each}
  </div>
  {#snippet footer()}
    <button class="btn primary" data-autofocus onclick={close}>Close</button>
  {/snippet}
</Modal>

<style>
  .cols {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 26px;
  }

  h3 {
    margin-bottom: 8px;
    font-size: 12px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--faint);
  }

  .row {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 6px 0;
    font-size: 13.5px;
  }

  .keys {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .or {
    font-size: 12px;
    color: var(--faint);
  }
</style>
