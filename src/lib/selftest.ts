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

    await step("generator", async () => {
      const info = await api.appInfo();
      const g = await api.generate("password", info.generator.password, info.generator.passphrase);
      if (g.value.length !== info.generator.password.length) throw new Error("wrong length");
      return `${Math.round(g.entropy_bits)} bits`;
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
      if (view.entries.length !== 1) throw new Error(`expected 1 entry, found ${view.entries.length}`);
      await api.lock();
      ui.onLocked(null);
    });
  } catch {
    // The failing step is already recorded.
  }

  await api.selfTestReport(ok, lines.join("\n")).catch(() => {});
}
