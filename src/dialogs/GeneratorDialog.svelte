<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorMessage } from "../lib/api";
  import type { Generated, GeneratorOptions, GeneratorSettings, PassphraseOptions } from "../lib/types";
  import { ui } from "../lib/ui.svelte";
  import { t } from "../lib/i18n.svelte";
  import ColoredText from "../components/ColoredText.svelte";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";
  import StrengthBar from "../components/StrengthBar.svelte";

  let { picker = false, close }: { picker?: boolean; close: (value: string | null) => void } = $props();

  const initial: GeneratorSettings | null = ui.info ? $state.snapshot(ui.info.generator) : null;
  let mode = $state<"password" | "passphrase">(initial?.mode === "passphrase" ? "passphrase" : "password");
  let pw = $state<GeneratorOptions | null>(initial?.password ?? null);
  let pp = $state<PassphraseOptions | null>(initial?.passphrase ?? null);
  let defaults: GeneratorSettings | null = null;
  let result = $state<Generated | null>(null);
  let error = $state<string | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;

  onMount(async () => {
    defaults = await api.generatorDefaults();
    pw ??= defaults.password;
    pp ??= defaults.passphrase;
  });

  const int = (v: unknown, lo: number, hi: number) => Math.max(lo, Math.min(hi, Math.floor(Number(v) || 0)));

  async function regenerate() {
    if (!pw || !pp) return;
    const mine = ++seq;
    const password: GeneratorOptions = {
      ...$state.snapshot(pw),
      length: int(pw.length, 4, 128),
      min_lower: int(pw.min_lower, 0, 128),
      min_upper: int(pw.min_upper, 0, 128),
      min_digits: int(pw.min_digits, 0, 128),
      min_symbols: int(pw.min_symbols, 0, 128),
    };
    const passphrase: PassphraseOptions = { ...$state.snapshot(pp), words: int(pp.words, 3, 20) };
    try {
      const r = await api.generate(mode, password, passphrase);
      if (mine !== seq) return;
      result = r;
      error = null;
      if (ui.info) ui.info.generator = { mode, password, passphrase };
    } catch (e) {
      if (mine !== seq) return;
      result = null;
      error = errorMessage(e);
    }
  }

  $effect(() => {
    // Track every option.
    void JSON.stringify(pw);
    void JSON.stringify(pp);
    void mode;
    clearTimeout(timer);
    timer = setTimeout(regenerate, 60);
  });

  async function copy() {
    if (!result) return;
    try {
      ui.toast(await api.copyText(result.value, mode === "password" ? t("Password") : t("Passphrase")));
    } catch (e) {
      ui.error(e);
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "r") {
      e.preventDefault();
      void regenerate();
    }
  }

  const classes = $derived([
    { key: "upper", label: t("Upper case (A-Z)"), use: "use_upper", min: "min_upper" },
    { key: "lower", label: t("Lower case (a-z)"), use: "use_lower", min: "min_lower" },
    { key: "digits", label: t("Numbers (0-9)"), use: "use_digits", min: "min_digits" },
    { key: "symbols", label: t("Symbols (!@#$...)"), use: "use_symbols", min: "min_symbols" },
  ] as const);
</script>

<Modal title={t("Password generator")} width={560} onclose={() => close(null)}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div {onkeydown}>
    <div class="segmented" role="radiogroup" aria-label={t("Type")}>
      <button role="radio" aria-checked={mode === "password"} class:active={mode === "password"} onclick={() => (mode = "password")}>
        <Icon name="key" size={15} /> {t("Password")}
      </button>
      <button role="radio" aria-checked={mode === "passphrase"} class:active={mode === "passphrase"} onclick={() => (mode = "passphrase")}>
        <Icon name="type" size={15} /> {t("Passphrase")}
      </button>
    </div>

    <div class="output" class:error={error !== null}>
      <div class="value selectable">
        {#if error}<span class="error-text">{error}</span>{:else if result}<ColoredText text={result.value} />{:else}&nbsp;{/if}
      </div>
      <div class="out-actions">
        <button class="icon-btn" data-autofocus title={t("Generate another ({key})", { key: `${ui.info?.platform === "macos" ? "⌘" : "Ctrl"}+R` })} onclick={regenerate}>
          <Icon name="refresh" />
        </button>
        <button class="icon-btn" title={t("Copy")} onclick={copy} disabled={!result}><Icon name="copy" /></button>
      </div>
    </div>
    <div class="meter">
      {#if result}
        <StrengthBar score={result.report.score} label={result.report.label} />
        <p class="hint">{t("{bits} bits of randomness · would take {time} to crack", { bits: Math.round(result.entropy_bits), time: result.report.crack_time })}</p>
      {/if}
    </div>

    {#if mode === "password" && pw}
      <div class="opts">
        <div class="length">
          <label class="field-label" for="gen-length">{t("Length")}</label>
          <div class="slider">
            <input type="range" min="4" max="64" bind:value={pw.length} aria-label={t("Length")} />
            <input id="gen-length" class="input num" type="number" min="4" max="128" bind:value={pw.length} />
          </div>
        </div>
        <div class="grid">
          <span class="field-label">{t("Include")}</span>
          <span class="field-label">{t("At least")}</span>
          {#each classes as c (c.key)}
            <label class="check"><input type="checkbox" bind:checked={pw[c.use]} /> {c.label}</label>
            <input class="input num" type="number" min="0" max="128" bind:value={pw[c.min]} disabled={!pw[c.use]} aria-label={t("Minimum {what}", { what: c.label })} />
          {/each}
        </div>
        <label class="check"><input type="checkbox" bind:checked={pw.exclude_ambiguous} /> {t("Avoid look-alike characters ({chars})", { chars: "0 O o 1 l I | ` ' \"" })}</label>
        <div class="two">
          <div>
            <label class="field-label" for="gen-symbols">{t("Allowed symbols")}</label>
            <div class="with-btn">
              <input id="gen-symbols" class="input mono" bind:value={pw.symbols} spellcheck="false" disabled={!pw.use_symbols} />
              <button class="btn" onclick={() => pw && defaults && (pw.symbols = defaults.password.symbols)} disabled={!pw.use_symbols}>{t("Default")}</button>
            </div>
          </div>
          <div>
            <label class="field-label" for="gen-exclude">{t("Never use")}</label>
            <input id="gen-exclude" class="input mono" bind:value={pw.exclude_chars} spellcheck="false" placeholder={t("e.g. {example}", { example: ";:," })} />
          </div>
        </div>
      </div>
    {:else if mode === "passphrase" && pp}
      <div class="opts">
        <div class="length">
          <label class="field-label" for="gen-words">{t("Words")}</label>
          <div class="slider">
            <input type="range" min="3" max="12" bind:value={pp.words} aria-label={t("Words")} />
            <input id="gen-words" class="input num" type="number" min="3" max="20" bind:value={pp.words} />
          </div>
        </div>
        <div class="row">
          <label class="field-label" for="gen-sep">{t("Separator")}</label>
          <input id="gen-sep" class="input mono sep" bind:value={pp.separator} maxlength="3" spellcheck="false" />
        </div>
        <label class="check"><input type="checkbox" bind:checked={pp.capitalize} /> {t("Capitalize words")}</label>
        <label class="check"><input type="checkbox" bind:checked={pp.include_number} /> {t("Include a number")}</label>
        <p class="hint">
          {t("Random words from a 7,776-word list. Easy to type and remember - great for your master password.")}
        </p>
      </div>
    {/if}
  </div>
  {#snippet footer()}
    {#if picker}
      <button class="btn" onclick={() => close(null)}>{t("Cancel")}</button>
      <button class="btn primary" disabled={!result} onclick={() => result && close(result.value)}>
        {mode === "password" ? t("Use this password") : t("Use this passphrase")}
      </button>
    {:else}
      <button class="btn" onclick={copy} disabled={!result}><Icon name="copy" size={16} /> {t("Copy")}</button>
      <button class="btn primary" onclick={() => close(null)}>{t("Close")}</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .segmented {
    margin-bottom: 14px;
  }

  .output {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 64px;
    padding: 10px 8px 10px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface-alt);
  }

  .value {
    flex: 1;
    min-width: 0;
    font-size: 19px;
    line-height: 1.4;
  }

  .output.error .value {
    font-size: 14px;
  }

  .out-actions {
    display: flex;
    flex: none;
  }

  .meter {
    min-height: 46px;
    margin: 10px 0 6px;
  }

  .meter .hint {
    margin-top: 4px;
  }

  .opts {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding-top: 14px;
    border-top: 1px solid var(--border);
  }

  .slider {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .slider input[type="range"] {
    flex: 1;
  }

  .num {
    width: 76px;
    flex: none;
  }

  .grid {
    display: grid;
    grid-template-columns: 1fr 76px;
    align-items: center;
    gap: 8px 16px;
  }

  .grid .field-label {
    margin: 0;
  }

  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
  }

  .with-btn {
    display: flex;
    gap: 6px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .row .field-label {
    margin: 0;
  }

  .sep {
    width: 76px;
    text-align: center;
  }
</style>
