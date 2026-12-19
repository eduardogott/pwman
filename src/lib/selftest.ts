// `PwMan.exe --self-test`: exercise the real IPC bridge and UI rendering, then report back.
// Runs only when the backend was started with --self-test (it uses a temporary data folder).

import { tick } from "svelte";
import { api, ApiError, errorMessage } from "./api";
import { ui } from "./ui.svelte";

const PASSWORD = "Self-test passphrase for PwMan 7!";

function waitFor(check: () => boolean, ms = 5000): Promise<void> {
  const start = Date.now();
  return new Promise((resolve, reject) => {
    const poll = () => {
      if (check()) return resolve();
      if (Date.now() - start > ms) return reject(new Error("timed out waiting for the UI"));
      setTimeout(poll, 50);
    };
    poll();
  });
}

export async function runSelfTest(): Promise<void> {
  const lines: string[] = [];
  let ok = true;

  async function step(name: string, fn: () => Promise<string | void>): Promise<void> {
    const started = performance.now();
    try {
      const detail = await fn();
      const ms = Math.round(performance.now() - started);
      lines.push(`PASS ui ${name}${detail ? `: ${detail}` : ""} (${ms} ms)`);
    } catch (e) {
      ok = false;
      lines.push(`FAIL ui ${name}: ${errorMessage(e)}`);
      throw e;
    }
  }

  try {
    await step("render lock screen", async () => {
      await waitFor(() => document.querySelector(".lock-screen") !== null);
      return `theme ${document.documentElement.dataset.theme}`;
    });

    await step("create vault", async () => {
      const path = await api.suggestVaultPath();
      const key = await api.createVault(path, PASSWORD);
      if (key.replaceAll("-", "").length !== 32) throw new Error(`unexpected recovery key length ${key.length}`);
      await api.recoveryKeyDone();
      return path;
    });

    let id = "";
    await step("save entry", async () => {
      const result = await api.saveEntry({
        id: null,
        title: "Self-test",
        username: "alex@example.com",
        password: "x7#Kp9!qLm2@",
        url: "example.com",
        notes: "Created by the self-test.",
        favorite: true,
        folder: "Tests/UI",
        tags: ["self-test"],
        fields: [{ name: "PIN", value: "1234", hidden: true }],
        totp: "otpauth://totp/PwMan:self-test?secret=JBSWY3DPEHPK3PXP&issuer=PwMan",
        template: "",
      });
      if (result.save_error) throw new Error(result.save_error);
      id = result.id;
      const entry = result.view.entries.find((e) => e.id === id);
      if (!entry?.has_totp || entry.folder !== "Tests/UI") throw new Error("entry not stored as expected");
      return `score ${entry.score} (${entry.label})`;
    });

    await step("render vault", async () => {
      ui.setView(await api.vaultState());
      ui.selectedId = id;
      await tick();
      await waitFor(() => document.querySelector(".entry-row") !== null && document.querySelector(".detail h1") !== null);
      const title = document.querySelector(".detail h1")?.textContent?.trim();
      if (title !== "Self-test") throw new Error(`detail shows "${title}"`);
      await waitFor(() => /\d{3} \d{3}/.test(document.querySelector(".totp .code")?.textContent ?? ""));
      return "list, detail and 2FA code rendered";
    });

    await step("reveal secrets", async () => {
      const pw = await api.reveal(id, { kind: "password" });
      const pin = await api.reveal(id, { kind: "field", index: 0 });
      if (pw !== "x7#Kp9!qLm2@" || pin !== "1234") throw new Error("revealed values differ");
    });

    await step("2FA code", async () => {
      const code = await api.totpCode(id);
      if (!/^\d{6}$/.test(code.code) || code.period !== 30) throw new Error(`unexpected code ${JSON.stringify(code)}`);
    });

    let cardId = "";
    await step("entry types", async () => {
      const blank = { id: null, username: "", password: "", url: "", notes: "", favorite: false, folder: "", tags: [], totp: "" };
      const card = await api.saveEntry({
        ...blank,
        title: "Self-test card",
        template: "card",
        fields: [
          { name: "Card number", value: "4111111111111111", hidden: true },
          { name: "Expiry date", value: "12/29", hidden: false },
        ],
      });
      cardId = card.id;
      const wifi = await api.saveEntry({
        ...blank,
        title: "Self-test Wi-Fi",
        password: "correct horse battery staple",
        template: "wifi",
        fields: [{ name: "Network name", value: "PwMan test", hidden: false }],
      });
      const view = wifi.view;
      if (view.counts.types.card !== 1 || view.counts.types.wifi !== 1) throw new Error(`type counts ${JSON.stringify(view.counts.types)}`);
      const qr = await api.wifiQr(wifi.id);
      if (qr.size < 21 || qr.modules.length !== qr.size * qr.size) throw new Error("bad Wi-Fi QR code");
      ui.setView(view);
      ui.selectedId = cardId;
      await tick();
      await waitFor(() => document.querySelector(".detail h1")?.textContent?.trim() === "Self-test card");
      const crumbs = document.querySelector(".detail .crumbs")?.textContent ?? "";
      if (!crumbs.includes("Payment card")) throw new Error(`detail shows "${crumbs.trim()}"`);
      if (view.backup.due) throw new Error("a brand new vault should not ask for a backup yet");
      return `card and Wi-Fi saved, QR ${qr.size}x${qr.size}`;
    });

    await step("archive and restore", async () => {
      let view = await api.archiveEntries([cardId]);
      if (view.counts.archived !== 1 || view.counts.all !== 2 || view.entries.length !== 3) {
        throw new Error(`after archiving: ${JSON.stringify(view.counts)}`);
      }
      ui.setView(view);
      ui.filter = { kind: "archived" };
      await tick();
      await waitFor(() => document.querySelectorAll(".entry-row").length === 1);
      if (!document.querySelector(".entry-row .sub")?.textContent?.includes("Archived")) throw new Error("archive view not shown");
      view = await api.restoreEntries([cardId]);
      if (view.counts.archived !== 0 || view.counts.all !== 3) throw new Error(`after restoring: ${JSON.stringify(view.counts)}`);
      ui.filter = { kind: "all" };
      ui.setView(view);
    });

    await step("emergency sheet", async () => {
      ui.printSheet = { recoveryKey: "ABCD-EFGH-JKMN-PQRS-TVWX-YZ01-2345-6789" };
      await tick();
      const sheet = document.querySelector(".print-sheet");
      const text = sheet?.textContent ?? "";
      ui.printSheet = null;
      if (!text.includes("TVWX") || !text.includes(ui.view?.path ?? "?")) throw new Error("sheet content is incomplete");
      if (getComputedStyle(sheet!).display !== "none") throw new Error("the sheet is visible on screen");
      return "rendered for printing only";
    });

    await step("generator", async () => {
      const info = await api.appInfo();
      const g = await api.generate("password", info.generator.password, info.generator.passphrase);
      if (g.value.length !== info.generator.password.length) throw new Error("wrong length");
      return `${Math.round(g.entropy_bits)} bits`;
    });

    await step("language", async () => {
      const lang = () => document.documentElement.lang;
      ui.info = await api.setLanguage("pt-BR");
      await tick();
      if (lang() !== "pt-BR") throw new Error(`lang is ${lang()}`);
      const menu = document.querySelector(".menubar")?.textContent ?? "";
      if (!menu.includes("Ferramentas")) throw new Error(`the menu is not translated: ${menu.slice(0, 60)}`);
      const info = await api.appInfo();
      const none = { ...info.generator.password, use_lower: false, use_upper: false, use_digits: false, use_symbols: false };
      let message = "";
      try {
        await api.generate("password", none, info.generator.passphrase);
      } catch (e) {
        message = errorMessage(e);
      }
      if (message !== "Selecione pelo menos um tipo de caractere.") throw new Error(`backend message: ${message}`);
      ui.info = await api.setLanguage("en");
      await tick();
      if (lang() !== "en") throw new Error("could not switch back to English");
      return "pt-BR and back";
    });

    await step("lock and unlock", async () => {
      await api.lock();
      ui.onLocked(null);
      await waitFor(() => document.querySelector(".lock-screen") !== null);
      try {
        await api.unlock("not the password");
        throw new Error("a wrong password was accepted");
      } catch (e) {
        if (!(e instanceof ApiError && e.code === "wrong_secret")) throw e;
      }
      const view = await api.unlock(PASSWORD);
      if (view.entries.length !== 3) throw new Error(`expected 3 entries, found ${view.entries.length}`);
      await api.lock();
      ui.onLocked(null);
    });
  } catch {
    // The failing step is already recorded.
  }

  await api.selfTestReport(ok, lines.join("\n")).catch(() => {});
}
