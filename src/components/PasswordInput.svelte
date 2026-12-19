<script lang="ts">
  import { t } from "../lib/i18n.svelte";
  import Icon from "./Icon.svelte";

  let {
    value = $bindable(""),
    placeholder = "",
    id = undefined,
    invalid = false,
    autofocus = false,
    disabled = false,
    onenter = undefined,
    oninput = undefined,
    showCaps = true,
    large = false,
  }: {
    value?: string;
    placeholder?: string;
    id?: string;
    invalid?: boolean;
    autofocus?: boolean;
    disabled?: boolean;
    onenter?: () => void;
    oninput?: () => void;
    showCaps?: boolean;
    large?: boolean;
  } = $props();

  let shown = $state(false);
  let caps = $state(false);

  function onkey(e: KeyboardEvent) {
    caps = e.getModifierState?.("CapsLock") ?? false;
    if (e.type === "keydown" && e.key === "Enter" && onenter) {
      e.preventDefault();
      onenter();
    }
  }
</script>

<div class="pw input" class:invalid class:large class:disabled>
  <input
    {id}
    type={shown ? "text" : "password"}
    class:mono={shown && value.length > 0}
    bind:value
    {placeholder}
    {disabled}
    spellcheck="false"
    autocomplete="off"
    data-autofocus={autofocus ? "" : undefined}
    onkeydown={onkey}
    onkeyup={onkey}
    oninput={() => oninput?.()}
    onblur={() => (caps = false)}
  />
  <button
    type="button"
    class="icon-btn"
    tabindex="-1"
    title={shown ? t("Hide") : t("Show")}
    onclick={() => (shown = !shown)}
    {disabled}
  >
    <Icon name={shown ? "eye-off" : "eye"} size={17} />
  </button>
</div>
{#if showCaps && caps}
  <div class="caps">{t("Caps Lock is on")}</div>
{/if}

<style>
  .pw {
    display: flex;
    align-items: center;
    padding: 0 3px 0 10px;
  }

  .pw.large {
    min-height: 42px;
  }

  .pw.disabled {
    opacity: 0.6;
  }

  input {
    flex: 1;
    min-width: 0;
    padding: 7px 0;
    border: none;
    background: transparent;
    outline: none;
  }

  .caps {
    margin-top: 5px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--danger);
  }
</style>
