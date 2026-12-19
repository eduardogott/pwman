<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { api, errorMessage } from "../lib/api";
  import { confirm } from "../lib/actions";
  import { avatarColor, avatarLetter, formatCode } from "../lib/format";
  import type { CustomField, EntryEdit, FieldSpec, StrengthReport, Template, TotpPreview } from "../lib/types";
  import { ui } from "../lib/ui.svelte";
  import { t, tData, tn, tParts } from "../lib/i18n.svelte";
  import { editorTitle, typeName, typeShort } from "../lib/templates";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";
  import PasswordInput from "../components/PasswordInput.svelte";
  import StrengthBar from "../components/StrengthBar.svelte";
  import TagInput from "../components/TagInput.svelte";
  import ChooseTotpDialog from "./ChooseTotpDialog.svelte";
  import GeneratorDialog from "./GeneratorDialog.svelte";

  let {
    id = null,
    folder = "",
    template: initialTemplate = "",
    close,
  }: { id?: string | null; folder?: string; template?: string; close: (id: string | null) => void } = $props();

  // svelte-ignore state_referenced_locally
  let edit = $state<EntryEdit>({
    id: null, title: "", username: "", password: "", url: "", notes: "",
    favorite: false, folder, tags: [], fields: [], totp: "", template: "",
  });
  let original = "";
  // svelte-ignore state_referenced_locally
  let loaded = $state(id === null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let report = $state<StrengthReport | null>(null);
  let totp = $state<TotpPreview[]>([]);
  let totpError = $state<string | null>(null);
  let remaining = $state(0);
  let scanning = $state<string | null>(null);

  const folders = $derived(ui.view?.folders.map((f) => f.path) ?? []);
  const allTags = $derived(ui.view?.tags.map((x) => x.name) ?? []);

  // ---------------------------------------------------------------- entry types

  const tpl = $derived(ui.template(edit.template));
  /** Template fields that are still empty are not saved (they come back when editing). */
  const specFor = (tpl: Template, name: string): FieldSpec | undefined =>
    tpl.fields.find((f) => f.name.toLowerCase() === name.trim().toLowerCase());
  const typed = $derived(edit.fields.map((f, i) => ({ f, i, spec: specFor(tpl, f.name) })).filter((x) => x.spec));
  const custom = $derived(edit.fields.map((f, i) => ({ f, i })).filter((x) => !specFor(tpl, x.f.name)));
  // Standard fields: shown when the type uses them, or when they hold something.
  const showUsername = $derived(tpl.username !== null || !!edit.username);
  const showPassword = $derived(tpl.password !== null || !!edit.password);
  const showUrl = $derived(tpl.url !== null || !!edit.url);
  const showTotp = $derived(tpl.totp || !!edit.totp);
  let concealed = $state<Record<number, boolean>>({});

  /** Switch the entry type, keeping every value that was typed in. */
  function setTemplate(next: string) {
    const from = ui.template(edit.template);
    const to = ui.template(next);
    // Drop the old type's fields that hold nothing (or just the default choice of a list).
    const unused = (f: CustomField) => {
      const spec = specFor(from, f.name);
      return !!spec && (!f.value || (spec.kind === "select" && f.value === spec.options[0]));
    };
    const kept = edit.fields.filter((f) => !unused(f));
    const missing = to.fields
      .filter((spec) => !kept.some((f) => f.name.trim().toLowerCase() === spec.name.toLowerCase()))
      .map((spec) => ({ name: spec.name, value: spec.kind === "select" ? spec.options[0] : "", hidden: spec.hidden }) satisfies CustomField);
    // The type's fields first, in its order, then everything else.
    const order = (f: CustomField) => {
      const idx = to.fields.findIndex((spec) => spec.name.toLowerCase() === f.name.trim().toLowerCase());
      return idx < 0 ? to.fields.length : idx;
    };
    edit.fields = [...kept, ...missing].sort((a, b) => order(a) - order(b));
    edit.template = to.id;
    concealed = {};
  }

  onMount(async () => {
    if (id) {
      try {
        edit = await api.entryForEdit(id);
      } catch (e) {
        ui.error(e);
        close(null);
        return;
      }
      setTemplate(edit.template);
    } else {
      setTemplate(initialTemplate);
    }
    original = JSON.stringify($state.snapshot(edit));
    loaded = true;
  });

  // Live password rating.
  let rateTimer: ReturnType<typeof setTimeout> | undefined;
  let rateSeq = 0;
  $effect(() => {
    const { password, username, title } = edit;
    clearTimeout(rateTimer);
    if (!password) {
      report = null;
      return;
    }
    const mine = ++rateSeq;
    rateTimer = setTimeout(async () => {
      const r = await api.ratePassword(password, id, username, title).catch(() => null);
      if (mine === rateSeq) report = r;
    }, 120);
  });

  // Live 2FA preview.
  let totpTimer: ReturnType<typeof setTimeout> | undefined;
  let totpSeq = 0;
  function parseTotp(text: string, delay: number) {
    clearTimeout(totpTimer);
    if (!text.trim()) {
      totp = [];
      totpError = null;
      return;
    }
    const mine = ++totpSeq;
    totpTimer = setTimeout(async () => {
      try {
        const previews = await api.parseTotp(text);
        if (mine !== totpSeq) return;
        totp = previews;
        totpError = null;
        remaining = previews[0]?.remaining ?? 0;
      } catch (e) {
        if (mine !== totpSeq) return;
        totp = [];
        totpError = errorMessage(e);
      }
    }, delay);
  }

  $effect(() => {
    parseTotp(edit.totp, 150);
  });

  const tick = setInterval(() => {
    if (!totp.length) return;
    remaining -= 1;
    if (remaining <= 0) parseTotp(edit.totp, 0);
  }, 1000);
  onDestroy(() => {
    clearInterval(tick);
    clearTimeout(rateTimer);
    clearTimeout(totpTimer);
  });

  async function useTotp(previews: TotpPreview[]) {
    let uri: string | null = previews[0].uri;
    if (previews.length > 1) uri = await ui.open<string>(ChooseTotpDialog, { previews });
    if (!uri) return;
    const chosen = previews.find((p) => p.uri === uri) ?? previews[0];
    edit.totp = uri;
    if (!edit.title.trim() && chosen.issuer) edit.title = chosen.issuer;
    if (!edit.username.trim() && chosen.account) edit.username = chosen.account;
  }

  async function scan(source: "screen" | "clipboard" | "file") {
    scanning = source;
    totpError = null;
    try {
      const previews = await api.scanQr(source);
      if (previews?.length) await useTotp(previews);
    } catch (e) {
      totpError = errorMessage(e);
    } finally {
      scanning = null;
    }
  }

  async function generate() {
    const value = await ui.open<string>(GeneratorDialog, { picker: true });
    if (value) edit.password = value;
  }

  function addField(hidden: boolean) {
    edit.fields = [...edit.fields, { name: "", value: "", hidden } satisfies CustomField];
    setTimeout(() => {
      const inputs = document.querySelectorAll<HTMLInputElement>(".field-name");
      inputs[inputs.length - 1]?.focus();
    });
  }

  function removeField(i: number) {
    edit.fields = edit.fields.filter((_, j) => j !== i);
  }

  async function save() {
    if (busy || !loaded) return;
    if (!edit.title.trim()) {
      error = t("Please give this entry a name.");
      document.getElementById("ed-title")?.focus();
      return;
    }
    if (totpError && edit.totp.trim()) {
      error = t("The 2FA setup key is not valid. Fix it or remove it.");
      return;
    }
    busy = true;
    error = null;
    try {
      const data = $state.snapshot(edit);
      data.fields = data.fields.filter((f) => f.value || !specFor(tpl, f.name));
      const result = await api.saveEntry(data);
      ui.setView(result.view);
      if (result.save_error) ui.toast(result.save_error, "error");
      else ui.toast(id ? t("Changes saved.") : t("Added “{name}”.", { name: edit.title.trim() }));
      close(result.id);
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }

  async function cancel() {
    if (busy) return;
    const dirty = loaded && JSON.stringify($state.snapshot(edit)) !== original;
    if (dirty && !(await confirm(t("Discard changes?"), t("Your changes to this entry will be lost."), t("Discard"), true))) return;
    close(null);
  }

  function onkeydown(e: KeyboardEvent) {
    const mod = e.ctrlKey || e.metaKey;
    if (mod && (e.key.toLowerCase() === "s" || e.key === "Enter")) {
      e.preventDefault();
      void save();
    } else if (mod && e.key.toLowerCase() === "g") {
      e.preventDefault();
      void generate();
    }
  }
</script>

{#snippet specInput(x: { f: CustomField; i: number; spec?: FieldSpec })}
  {@const spec = x.spec!}
  {@const fid = `ed-f${x.i}`}
  <div class:wide={spec.kind === "multiline"}>
    <label class="field-label" for={fid}>{tData(spec.name)}</label>
    {#if spec.kind === "select"}
      <select id={fid} class="input" bind:value={x.f.value}>
        <option value="">-</option>
        {#each spec.options as o (o)}<option value={o}>{tData(o)}</option>{/each}
        {#if x.f.value && !spec.options.includes(x.f.value)}<option value={x.f.value}>{x.f.value}</option>{/if}
      </select>
    {:else if spec.kind === "multiline"}
      <div class="with-btn">
        <textarea
          id={fid}
          class="input grow mono-area"
          class:concealed={x.f.hidden && concealed[x.i] !== false}
          bind:value={x.f.value}
          rows="4"
          spellcheck="false"
          placeholder={tData(spec.placeholder)}
        ></textarea>
        {#if x.f.hidden}
          <button class="icon-btn" title={concealed[x.i] !== false ? t("Show") : t("Hide")} onclick={() => (concealed[x.i] = concealed[x.i] === false)}>
            <Icon name={concealed[x.i] !== false ? "eye" : "eye-off"} size={17} />
          </button>
        {/if}
      </div>
    {:else if x.f.hidden}
      <PasswordInput id={fid} bind:value={x.f.value} placeholder={tData(spec.placeholder)} showCaps={false} />
    {:else}
      <input
        id={fid}
        class="input"
        class:mono={spec.kind === "card-number" || spec.kind === "expiry"}
        bind:value={x.f.value}
        placeholder={tData(spec.placeholder)}
        inputmode={spec.kind === "card-number" || spec.kind === "pin" ? "numeric" : spec.kind === "email" ? "email" : spec.kind === "phone" ? "tel" : undefined}
        spellcheck="false"
        autocomplete="off"
      />
    {/if}
  </div>
{/snippet}

<Modal title={editorTitle(tpl, !!id)} width={700} onclose={cancel} {busy}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="editor" {onkeydown}>
    <div class="types" role="radiogroup" aria-label={t("Type")}>
      {#each ui.templates as ty (ty.id)}
        <button
          class="type-chip"
          class:active={edit.template === ty.id}
          role="radio"
          aria-checked={edit.template === ty.id}
          title={typeName(ty)}
          onclick={() => setTemplate(ty.id)}
        >
          <Icon name={ty.icon} size={15} /> {typeShort(ty)}
        </button>
      {/each}
    </div>

    <div class="title-row">
      <span class="avatar big" style="background: {avatarColor(edit.title)}">
        {#if tpl.id}<Icon name={tpl.icon} size={22} stroke={1.9} />{:else}{avatarLetter(edit.title)}{/if}
      </span>
      <div class="grow">
        <label class="field-label" for="ed-title">{t("Name")}</label>
        <input id="ed-title" class="input title" bind:value={edit.title} placeholder={tpl.title_placeholder ? tData(tpl.title_placeholder) : t("e.g. {example}", { example: "GitHub" })} spellcheck="false" data-autofocus />
      </div>
      <label class="check fav" title={t("Favorites are listed first")}>
        <input type="checkbox" bind:checked={edit.favorite} />
        <Icon name={edit.favorite ? "star-filled" : "star"} size={17} /> {t("Favorite")}
      </label>
    </div>

    {#if tpl.id === "note"}
      <div>
        <label class="field-label" for="ed-notes">{tData(tpl.notes)}</label>
        <textarea id="ed-notes" class="input" bind:value={edit.notes} rows="10" spellcheck="false"></textarea>
      </div>
    {/if}

    {#snippet urlInput()}
      <div>
        <label class="field-label" for="ed-url">{tpl.url ? tData(tpl.url) : t("Website")}</label>
        <input id="ed-url" class="input" bind:value={edit.url} placeholder="example.com" spellcheck="false" />
      </div>
    {/snippet}

    {#if showUsername}
      <div class="two">
        <div>
          <label class="field-label" for="ed-user">{!tpl.id ? t("Username or email") : tpl.username ? tData(tpl.username) : t("Username")}</label>
          <input id="ed-user" class="input" bind:value={edit.username} spellcheck="false" autocomplete="off" />
        </div>
        {#if showUrl}{@render urlInput()}{/if}
      </div>
    {/if}

    {#snippet typedFields()}
      {#if typed.length}
        <div class="spec-grid">
          {#each typed as x (x.i)}{@render specInput(x)}{/each}
        </div>
      {/if}
      {#if showUrl && !showUsername}
        <div class="two">{@render urlInput()}</div>
      {/if}
    {/snippet}

    <!-- Login-like types (bank, server): username and password first. Others: their own fields first. -->
    {#if !showUsername}{@render typedFields()}{/if}

    {#if showPassword}
    <div>
      <label class="field-label" for="ed-password">{tpl.password ? tData(tpl.password) : t("Password")}</label>
      <div class="with-btn">
        <div class="grow"><PasswordInput id="ed-password" bind:value={edit.password} /></div>
        <button class="btn" onclick={generate} title={t("Password generator ({key})", { key: "Ctrl+G" })}><Icon name="dice" size={17} /> {t("Generate")}</button>
      </div>
      <div class="meter">
        {#if report}
          <StrengthBar score={report.score} label={report.label} compact />
          <p class="hint">
            {#if report.reused_count > 0}<span class="error-text">{tn("Also used by another entry.", "Also used by {n} other entries.", report.reused_count)}</span>{/if}
            {report.feedback[0] ?? t("Would take {time} to crack.", { time: report.crack_time })}
          </p>
        {/if}
      </div>
    </div>
    {/if}

    {#if showUsername}{@render typedFields()}{/if}

    {#if showTotp}
    <section class="totp card">
      <div class="totp-head">
        <span class="field-label"><Icon name="shield" size={14} /> {t("2FA code (authenticator)")}</span>
        {#if edit.totp}<button class="btn link" onclick={() => (edit.totp = "")}>{t("Remove")}</button>{/if}
      </div>
      <PasswordInput bind:value={edit.totp} placeholder={t("Paste the setup key or otpauth:// link")} showCaps={false} invalid={totpError !== null && edit.totp.trim() !== ""} />
      <div class="scan">
        <button class="btn" onclick={() => scan("screen")} disabled={scanning !== null} title={t("Find a QR code anywhere on your screen")}>
          <Icon name="monitor" size={16} /> {scanning === "screen" ? t("Scanning…") : t("Scan QR on screen")}
        </button>
        <button class="btn" onclick={() => scan("clipboard")} disabled={scanning !== null} title={t("Read a QR code from a copied image or screenshot")}>
          <Icon name="clipboard" size={16} /> {t("From clipboard")}
        </button>
        <button class="btn" onclick={() => scan("file")} disabled={scanning !== null} title={t("Read a QR code from an image file")}>
          <Icon name="image" size={16} /> {t("Image file…")}
        </button>
      </div>
      {#if totpError && (edit.totp.trim() || scanning === null)}
        <p class="hint error-text">{totpError}</p>
      {:else if totp.length}
        <div class="totp-ok">
          <Icon name="check" size={16} />
          <span><strong>{totp[0].issuer || edit.title || "2FA"}</strong>{totp[0].account ? ` · ${totp[0].account}` : ""}</span>
          <span class="code mono">{formatCode(totp[0].code)}</span>
          <span class="hint">{remaining}s</span>
          {#if totp.length > 1}<button class="btn link" onclick={() => useTotp(totp)}>{t("Choose account ({n})…", { n: totp.length })}</button>{/if}
        </div>
      {:else}
        <p class="hint">
          {#each tParts("On the website, turn on two-factor authentication with an “authenticator app”. Show the QR code on screen and click {button}, or copy the setup key and paste it above.") as part, i (i)}{#if part.slot}<em>{t("Scan QR on screen")}</em>{:else}{part.text}{/if}{/each}
        </p>
      {/if}
    </section>
    {/if}

    <div class="two">
      <div>
        <label class="field-label" for="ed-folder">{t("Folder")}</label>
        <input id="ed-folder" class="input" bind:value={edit.folder} list="ed-folders" placeholder={t("No folder")} spellcheck="false" />
        <datalist id="ed-folders">
          {#each folders as f (f)}<option value={f}></option>{/each}
        </datalist>
      </div>
      <div>
        <label class="field-label" for="ed-tags">{t("Tags")}</label>
        <TagInput id="ed-tags" bind:tags={edit.tags} suggestions={allTags} />
      </div>
    </div>

    <div>
      <span class="field-label">{typed.length ? t("More fields") : t("Custom fields")}</span>
      {#each custom as { f: field, i } (i)}
        <div class="field-row">
          <input class="input field-name" bind:value={field.name} placeholder={t("Name (e.g. PIN)")} spellcheck="false" aria-label={t("Field name")} />
          <div class="grow">
            {#if field.hidden}
              <PasswordInput bind:value={field.value} placeholder={t("Value")} showCaps={false} />
            {:else}
              <input class="input" bind:value={field.value} placeholder={t("Value")} spellcheck="false" aria-label={t("Field value")} />
            {/if}
          </div>
          <button
            class="icon-btn"
            class:active={field.hidden}
            title={field.hidden ? t("Hidden like a password - click to make it visible") : t("Visible - click to hide it like a password")}
            onclick={() => (field.hidden = !field.hidden)}
          >
            <Icon name={field.hidden ? "eye-off" : "eye"} size={17} />
          </button>
          <button class="icon-btn" title={t("Remove field")} onclick={() => removeField(i)}><Icon name="trash" size={17} /></button>
        </div>
      {/each}
      <div class="add-fields">
        <button class="btn" onclick={() => addField(false)}><Icon name="plus" size={16} /> {t("Text field")}</button>
        <button class="btn" onclick={() => addField(true)}><Icon name="lock" size={16} /> {t("Hidden field")}</button>
      </div>
    </div>

    {#if tpl.id !== "note"}
      <div>
        <label class="field-label" for="ed-notes">{tData(tpl.notes)}</label>
        <textarea id="ed-notes" class="input" bind:value={edit.notes} rows="3" spellcheck="false"></textarea>
      </div>
    {/if}

    {#if error}<p class="error-text">{error}</p>{/if}
  </div>
  {#snippet footer()}
    <span class="hint keys">{#each tParts("{key} to save") as part, i (i)}{#if part.slot}<kbd>Ctrl</kbd>+<kbd>S</kbd>{:else}{part.text}{/if}{/each}</span>
    <button class="btn" onclick={cancel} disabled={busy}>{t("Cancel")}</button>
    <button class="btn primary" onclick={save} disabled={busy || !loaded}>{busy ? t("Saving…") : t("Save")}</button>
  {/snippet}
</Modal>

<style>
  .editor {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .types {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: -4px;
  }

  .type-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 30px;
    padding: 0 7px;
    border: 1px solid var(--border);
    border-radius: 15px;
    background: var(--surface);
    color: var(--muted);
    font: inherit;
    font-size: 13px;
    cursor: pointer;
  }

  .type-chip:hover {
    background: var(--hover);
    color: var(--text);
  }

  .type-chip.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, var(--surface));
    color: var(--accent);
    font-weight: 600;
  }

  .spec-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
  }

  .spec-grid .wide {
    grid-column: 1 / -1;
  }

  .mono-area {
    font-family: var(--mono);
    font-size: 12.5px;
    resize: vertical;
  }

  .concealed {
    -webkit-text-security: disc;
  }

  .title-row {
    display: flex;
    align-items: flex-end;
    gap: 14px;
  }

  .avatar.big {
    width: 46px;
    height: 46px;
    border-radius: 12px;
    font-size: 20px;
  }

  .title {
    font-size: 16px;
    font-weight: 600;
  }

  .fav {
    height: 36px;
    color: var(--muted);
    font-weight: 500;
  }

  .fav input {
    display: none;
  }

  .fav:has(input:checked) {
    color: #e3a008;
  }

  .grow {
    flex: 1;
    min-width: 0;
  }

  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
  }

  .with-btn {
    display: flex;
    gap: 8px;
    align-items: flex-start;
  }

  .with-btn .btn {
    height: 36px;
  }

  .meter {
    min-height: 40px;
    margin-top: 8px;
  }

  .meter .hint {
    margin-top: 3px;
  }

  .totp {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px 14px;
    background: var(--bg);
  }

  .totp-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .totp-head .field-label {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
  }

  .scan {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .totp-ok {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--success);
    font-size: 13.5px;
  }

  .totp-ok span {
    color: var(--text);
  }

  .totp-ok .code {
    margin-left: auto;
    font-size: 16px;
    font-weight: 600;
    letter-spacing: 0.05em;
  }

  .totp-ok .hint {
    color: var(--muted);
    min-width: 28px;
  }

  .field-row {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 8px;
  }

  .field-name {
    width: 190px;
    flex: none;
  }

  .add-fields {
    display: flex;
    gap: 8px;
  }

  .keys {
    margin-right: auto;
  }
</style>
