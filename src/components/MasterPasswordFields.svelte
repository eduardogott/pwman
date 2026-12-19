<script lang="ts">
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import type { StrengthReport } from "../lib/types";
  import PasswordInput from "./PasswordInput.svelte";
  import StrengthBar from "./StrengthBar.svelte";

  let {
    password = $bindable(""),
    valid = $bindable(false),
    replacing = false,
    onenter = undefined,
    autofocus = true,
  }: {
    password?: string;
    valid?: boolean;
    /** Setting a new master password for an existing vault. */
    replacing?: boolean;
    onenter?: () => void;
    autofocus?: boolean;
  } = $props();

  let confirm = $state("");
  let report = $state<StrengthReport | null>(null);
  let problem = $state<string | null>(null);
  let touchedConfirm = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;

  $effect(() => {
    const pw = password;
    clearTimeout(timer);
    if (!pw) {
      report = null;
      problem = null;
      return;
    }
    const mine = ++seq;
    timer = setTimeout(async () => {
      const [r, p] = await Promise.all([api.ratePassword(pw), api.checkMasterPassword(pw)]);
      if (mine === seq) {
        report = r;
        problem = p;
      }
    }, 120);
  });

  const mismatch = $derived(confirm.length > 0 && confirm !== password && (touchedConfirm || confirm.length >= password.length));

  $effect(() => {
    valid = password.length > 0 && report !== null && problem === null && confirm === password;
  });
</script>

<div class="fields">
  <div>
    <label class="field-label" for="mp-new">{replacing ? t("New master password") : t("Master password")}</label>
    <PasswordInput id="mp-new" bind:value={password} placeholder={t("At least 8 characters - a passphrase is ideal")} {autofocus} large />
    <div class="meter">
      {#if report}
        <StrengthBar score={report.score} label={report.label} />
        <p class="hint" class:error-text={problem !== null}>
          {#if problem}{problem}{:else if report.score >= 80}{t("Great choice. It would take {time} to crack.", { time: report.crack_time })}{:else}{t("It would take {time} to crack.", { time: report.crack_time })}{/if}
        </p>
      {:else}
        <p class="hint">{t("Tip: 4-6 random words (try the passphrase generator) are easy to remember and very hard to crack.")}</p>
      {/if}
    </div>
  </div>
  <div>
    <label class="field-label" for="mp-confirm">{replacing ? t("Confirm the new master password") : t("Confirm the master password")}</label>
    <PasswordInput
      id="mp-confirm"
      bind:value={confirm}
      placeholder={t("Type it again")}
      invalid={mismatch}
      oninput={() => (touchedConfirm = false)}
      onenter={() => {
        touchedConfirm = true;
        if (valid) onenter?.();
      }}
      large
    />
    {#if mismatch}<p class="hint error-text">{t("The two passwords don't match.")}</p>{/if}
  </div>
</div>

<style>
  .fields {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .meter {
    margin-top: 10px;
    min-height: 44px;
  }

  .meter .hint {
    margin-top: 5px;
  }
</style>
