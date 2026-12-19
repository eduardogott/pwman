# PwMan: offline password manager

PwMan is a desktop password manager for Windows that stores everything in one encrypted file on your
computer. It has no account, no cloud and no sync, and it never makes network requests.

It is written in **Rust** (encryption, vault, 2FA, scoring) with a **Tauri** window and a **Svelte +
TypeScript** interface.

![PwMan main window](docs/screenshot-main.png)

<details>
<summary>Dark theme</summary>

![PwMan in dark mode](docs/screenshot-dark.png)

</details>

## Features

| | |
|---|---|
| **Master password + recovery key** | Everything is encrypted with a key derived from your master password. A random recovery key is created with the vault and can reset the master password if you forget it. |
| **2FA codes (TOTP)** | Each entry can store a 2FA secret and shows the current 6- or 8-digit code with a countdown, next to the password. Paste the setup key or `otpauth://` link, **scan a QR code anywhere on your screen**, read one from a copied screenshot, or open an image file. Google Authenticator "Transfer accounts" QR codes are also accepted. |
| **Password health rating** | Every password gets a score from 0 to 100, built from four sub-scores: **guessability** (dictionary words, keyboard patterns, common/leaked passwords, via zxcvbn), **length**, **character variety** and **age**. Reused passwords are flagged too. See [How the score is calculated](#how-the-score-is-calculated). |
| **Password generator** | Choose the length (4–128), upper case, lower case, numbers and symbols, a **minimum count for each type**, the symbols allowed and characters never to use, or avoid look-alike characters. Passphrase mode generates random words, e.g. `Tidal-Ember7-Gravel-Orchid-Canopy`. |
| **Security report** | A score for the whole vault, plus lists of weak, reused and old passwords and accounts without 2FA. Click an item to jump to it. |
| **Entry types** | Logins, plus templates for **payment cards**, **Wi-Fi networks**, **secure notes**, **identity documents**, **bank accounts**, **servers** and **software licences**, each with its own fields (card number, expiry, PIN, network name, IBAN, SSH key...). Pick one with the arrow next to **New**; the sidebar can show one type at a time. A Wi-Fi entry shows a **QR code** that phones scan to join the network. |
| **Archive, never delete** | Nothing is ever deleted. **Archive** (`Del`) moves an entry to the **Archive** at the bottom of the sidebar, out of search, folders, tags and the security report, with an **Undo** button. Open the Archive to look at old entries or **Restore** them. |
| **Folders, tags and custom fields** | Put entries in folders (nested, e.g. `Work/Servers`) and give them any number of tags. Drag an entry onto a folder in the sidebar, or right-click it → **Move to folder**. Add custom fields such as a PIN, an account number or a security question; mark a field **hidden** to mask it and copy it like a password. |
| **Large type** | Shows a password, or any hidden field such as a card number, PIN or licence key, in big, numbered characters with digits and symbols in different colours, for typing it on a TV, phone or console. `Ctrl+Shift+P` or the **T** button. |
| **Emergency sheet** | `Ctrl+P` prints one A4 page with your recovery key (printed, or boxes to fill in by hand), where the vault and its backups are, and the steps to get back in. Offered when the vault is created and in Settings. |
| **Merge two vaults** | Changed a copy of your vault on another computer or a USB stick as well? **File → Merge another vault…** brings the two together. Entries are matched one by one and the most recent change wins; nothing is deleted and no password is lost (older ones go into the password history). You see what will change first, and a backup is saved before anything is written. |
| **English or Portuguese** | The whole interface, the messages, the emergency sheet, the recovery-key file and the installer are in English and Brazilian Portuguese. PwMan follows the Windows display language; change it on the lock screen or in **Settings → Appearance**. |
| **Simple UI** | Search (also matches notes, folders, tags and custom fields), favorites, one-click copy, right-click menus, light/dark/system theme, keyboard shortcuts. |

### Also included

- **Auto-lock** after a period of inactivity (default 5 min), when Windows is locked (Win+L), and optionally on minimize.
- **Clipboard protection.** Copied passwords are cleared after 30 s (only if the clipboard still holds them) and kept out of Windows clipboard history and cloud clipboard.
- **Password history.** When you change a password, the old one is kept (last 20) with the date it was replaced.
- **Encrypted automatic backups.** The first time you save in a session, PwMan copies the previous version of the vault to a `backups` folder and keeps the last 10. Each backup is a full vault that opens with your master password or recovery key.
- **Backup reminder.** Those backups sit on the same disk, so PwMan also reminds you to save a copy somewhere else (a USB stick, another drive) every 30 days, and a week after you create the vault. Change the interval or switch it off in **Settings → Backups**.
- **Import** from Chrome, Edge, Firefox, Brave, Bitwarden, LastPass, 1Password, KeePass/KeePassXC, Proton Pass and Dashlane CSV exports, including their folders/groups, tags, 2FA secrets and (Bitwarden) custom fields. You see a preview first, duplicates are skipped, and PwMan offers to delete the CSV afterwards. **Export** to CSV asks for your master password again; it includes archived entries and keeps each entry's type (`type` and `archived` columns), so an export imports back as it was.
- **Screen-capture protection** (optional) hides the window from screenshots and screen sharing.
- **Caps Lock warning** on password fields.
- **Tamper detection.** If any byte of the vault file is changed, the change is detected.
- **Single instance.** Starting PwMan again brings the open window to the front instead of opening the vault twice.

### Keyboard shortcuts

| Keys | Action | Keys | Action |
|---|---|---|---|
| `Ctrl+F` | Search | `Ctrl+N` | New entry |
| `Ctrl+C` | Copy password | `Ctrl+E` / `Enter` | Edit entry |
| `Ctrl+B` | Copy username | `Del` | Archive (or restore) entry |
| `Ctrl+T` | Copy 2FA code | `Ctrl+Shift+N` | New folder |
| `Ctrl+U` | Open website | `Ctrl+G` | Password generator |
| `Ctrl+Shift+P` | Large type | `Ctrl+,` | Settings |
| `Ctrl+L` | Lock | `F1` | All shortcuts |
| `Ctrl+P` | Print emergency sheet | | |

## Install (Windows 10/11)

1. Download `PwMan-Setup-<version>.exe` from the
   [Releases](https://github.com/eduardogott/pwman/releases) page, or from the latest
   [Build workflow run](https://github.com/eduardogott/pwman/actions/workflows/build.yml) (artifact at the bottom of the run page).
2. Run it. No administrator rights are needed: it installs for your user only, in `%LOCALAPPDATA%\PwMan`.
3. Start **PwMan** from the Start menu, create your vault, and **save your recovery key** somewhere offline.

**Portable version.** `PwMan-Portable-<version>.zip` needs no installation: unzip it anywhere (a USB stick
works) and run `PwMan.exe`. Because of the `portable.txt` file next to it, the vault, backups, settings and
the window's cache all stay in a `Data` folder beside the program, and nothing is written to your user
profile. Delete `portable.txt` to use the normal folder instead. Only one PwMan runs at a time, so close an
installed PwMan before starting the portable one. It also needs WebView2 (see below), which it can't
install on its own.

**Check the download (optional).** Each release lists the SHA-256 checksum of every file, in the notes and
in `SHA256SUMS.txt`. In PowerShell, `Get-FileHash .\PwMan-Setup-<version>.exe` prints the checksum to
compare.

PwMan uses the Microsoft Edge WebView2 runtime, which is already part of Windows 11 and of Windows 10 with
current updates. On a PC without it, the installer downloads it from Microsoft once.

> **"Windows protected your PC" / SmartScreen:** the installer isn't code-signed, so Windows may warn
> about an unknown publisher. Click **More info → Run anyway**. You can also build the installer yourself
> from this source code (see below). Code-signing certificates aren't free: the one free route is
> [SignPath Foundation](https://signpath.org/), which signs open-source projects with an OSI-approved licence
> (PwMan is MIT-licensed, so it can apply) once the project is accepted, and the publisher shown is then
> "SignPath Foundation". Microsoft's [Artifact Signing](https://azure.microsoft.com/pricing/details/artifact-signing/)
> is a paid monthly service.

### Where is my data?

| What | Location |
|---|---|
| Vault (encrypted) | `%APPDATA%\PwMan\vault.pwm` |
| Automatic encrypted backups | `%APPDATA%\PwMan\backups\` |
| Preferences (not secret: theme, generator options, recent vaults) | `%APPDATA%\PwMan\settings.json` |

With the portable version, all of this is in the `Data` folder next to `PwMan.exe` instead.

Uninstalling PwMan does **not** delete your vault (the uninstaller's "delete app data" box only removes the
window's cache). To move PwMan to another PC, copy `vault.pwm` over and use **File → Open vault…**. To
restore a backup, open the backup file the same way.

### Coming from PwMan 0.1 (the Python version)?

The vault format changed with the rewrite, so 0.2 can't open 0.1 vaults (it tells you so instead of
failing silently). To move your data: in the old version use **File → Export passwords (CSV)…**, then in the new one
**File → Import from CSV**, and let PwMan delete the CSV file when it's done. Folders, tags, custom fields
and 2FA secrets are carried over.

## How the score is calculated

Four sub-scores from 0 to 100 (linear between the listed points):

| Guessability (G): zxcvbn guesses | 1 | 10⁴ | 10⁶ | 10⁸ | 10¹⁰ | 10¹² | 10¹⁴ | 10¹⁶+ |
|---|---|---|---|---|---|---|---|---|
| **G** | 0 | 5 | 15 | 30 | 55 | 75 | 90 | 100 |

| Length (L): characters | 0 | 4 | 6 | 8 | 10 | 12 | 14 | 16 | 20+ |
|---|---|---|---|---|---|---|---|---|---|
| **L** | 0 | 5 | 15 | 30 | 50 | 65 | 78 | 88 | 100 |

- **Variety (V)** = {1 type: 20, 2: 50, 3: 80, 4: 100} × min(1, 0.4 + unique characters / length).
  The types are lower case, upper case, digits and symbols.
- **Age (A)**, relative to *Recommend changing passwords after N days* in Settings (default 365):
  100 until N days, then falling linearly to 0 at 3N days.

```
quality = 0.5·G + 0.3·L + 0.2·V
quality = min(quality, G + 10)            a guessable password can't be rescued by length/variety
score   = quality × (1 − 0.25 × (1 − A/100))   age costs at most 25 %, and nothing before N days
if the password is reused in another entry:   score = min(score, 35)
```

Labels: 0–19 Very weak · 20–39 Weak · 40–59 Fair · 60–79 Good · 80–100 Strong. A password counts as
*old* once it reaches N days; choosing "Ignore age" switches the age penalty off. Example:
`Summer2024!` has G = 26, L = 58, V = 100, so quality = 50.4, capped at 36 → **Weak**. A perfect password
stays at 100 for a year (default N), is 88 after two years and bottoms out at 75 (**Good**) after three.

## Security design

```
master password ──Argon2id (256 MiB, 4 passes)──► key A ──AES-256-GCM──┐
                                                                        ├─► wrapped copies of the vault key
recovery key ─────Argon2id (256 MiB, 4 passes)──► key B ──AES-256-GCM──┘

random 256-bit vault key ──AES-256-GCM──► entries + settings   (file header authenticated as AAD)
```

- **Argon2id** is a memory-hard key derivation function, so each password guess costs about 256 MiB of
  RAM. That makes GPU and ASIC brute-forcing very expensive. One unlock takes about 0.5–1 s.
- **AES-256-GCM** is authenticated encryption, so changes to the file are detected instead of producing garbage.
- The **recovery key** is 160 random bits, written as 32 easy-to-read characters (`XXXX-XXXX-…`). With
  either the master password or the recovery key you can open the vault, so keep the recovery key offline,
  for example printed or on a USB stick, and **not** next to the vault file.
- Changing the master password re-encrypts only the vault key. Your recovery key keeps working.
  Backups made *before* the change still open with the old password.
- Saves are **atomic** (written to a temporary file, read back and checked, then renamed), so a crash or
  power cut can't leave a half-written vault.
- **Secrets stay in Rust.** The interface only receives a password when you reveal or edit it; copying
  happens in Rust, and keys, passwords and decrypted data are wiped from memory (`zeroize`) when the vault
  locks. The window runs with a strict Content Security Policy and can call only PwMan's own commands.
- **No network code.** PwMan never connects to the internet, including for update checks, telemetry or
  favicons. The only time it opens anything online is when you click "Open website", which hands the
  link to your browser.

**Limitations.** Text shown in the window (a revealed password, a 2FA code) also lives briefly in the
WebView's memory, which PwMan can't wipe. Malware running as your user (a keylogger, for example) can
capture your master password; no password manager can protect against a compromised PC.

## Build from source

Requirements: [Rust](https://rustup.rs) (stable, 1.88 or newer) and [Node.js](https://nodejs.org) 22.
On Linux you also need the WebKitGTK development packages
(`libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev` on Ubuntu).

```powershell
npm ci
npm run tauri dev      # run with live reload
npm run tauri build    # release build + installer in target\release\bundle\nsis\
```

Checks:

```powershell
cargo test --workspace                                   # vault, crypto, RFC 6238 vectors, scoring, CSV, QR...
cargo clippy --workspace --all-targets -- -D warnings
npm run check                                            # svelte-check / TypeScript
```

### Fuzzing

The parsers that read untrusted input (the vault file, the decrypted vault contents, CSV imports, 2FA
setup keys and `otpauth://` links, and the text clean-up for folders, tags and dates) are fuzzed with
[cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) / libFuzzer. Each target also checks that what it
parses survives a round trip (save → load, export → import, parse → URI → parse). It needs a nightly
toolchain; see [`fuzz/README.md`](fuzz/README.md):

```powershell
cargo install cargo-fuzz --version 0.13.2 --locked
cd fuzz
cargo +nightly fuzz run csv_import corpus/csv_import seeds/csv_import -- -max_total_time=300
```

### Self-test

Every build has a built-in end-to-end check: `PwMan.exe --self-test report.txt` creates a vault in a
temporary folder, runs the Rust checks, then drives the real window through the same IPC calls the
interface uses (create, save, reveal, 2FA, lock, unlock), writes a PASS/FAIL report and exits with 0 or 1.
Your real vault is never touched.

The GitHub Actions workflow (`.github/workflows/build.yml`) runs on every push. On Linux it checks the
formatting, runs clippy, the tests and `svelte-check`, and runs the self-test in a virtual display. On
Windows it runs the tests, builds the app and the NSIS installer, runs the built `.exe`'s self-test, then
installs it silently, runs the installed app's self-test and uninstalls it, then builds the portable zip and
checks that its self-test writes nothing to the user profile. A third job runs every fuzz target for a minute, and
a fourth checks the dependencies for known vulnerabilities and licence problems with
[cargo-deny](https://github.com/EmbarkStudios/cargo-deny) (`deny.toml`) and `npm audit`.

Every night, `.github/workflows/nightly.yml` fuzzes each target for 20 minutes, starting from the inputs
found on earlier nights, and runs the dependency audit again, so a newly published advisory is noticed
even when nothing was pushed. GitHub emails the repository owner when a scheduled run fails; a crashing
input is attached to the run as an artifact.

### Translations

The interface text is written in English, and that text is the key: `src/locales/pt-BR.json` maps each
English sentence to its Portuguese version, and both the Svelte UI (`t()`, `tn()` for plurals) and the Rust
code (`tr!`, `trn!`) read the same file. `npm run check:i18n` (also in CI) lists texts with no translation,
translations nothing uses, and placeholders such as `{name}` that don't match. To add a language, add a
catalog next to it and a plural rule in `src/lib/i18n.svelte.ts` and `crates/pwman-core/src/i18n.rs`.

### Releasing

`main` is protected: changes go in through a pull request, and it can only be merged once the CI jobs pass.
Releases are published from `main`. To release version `X.Y.Z`:

1. Set the version in `Cargo.toml` (`[workspace.package]`), `src-tauri/tauri.conf.json`, `package.json` and
   `package-lock.json` (`npm version X.Y.Z --no-git-tag-version` does the last two), then run `cargo check`
   to update `Cargo.lock`. CI fails if the four numbers differ.
2. Write the release notes in `docs/release-notes/vX.Y.Z.md`.
3. Open a pull request to `main` and merge it once CI is green.

When `main` gets a version that has no tag yet, the workflow runs all its jobs and, if they pass, tags that
commit `vX.Y.Z` and creates a GitHub Release with the installer, the portable zip, `SHA256SUMS.txt` and
the notes (with the checksums added at the end). Pushing a `vX.Y.Z` tag
yourself does the same (the tag must match the version).

## Project layout

```
crates/pwman-core/   Rust library with no UI: crypto, vault file, TOTP, strength scoring, generator,
                     entry templates, CSV import/export, security report, settings (+ unit tests)
src-tauri/           Tauri app: commands the UI can call, clipboard, QR scanning, auto-lock,
                     Windows integration (Win+L, screen capture), self-test, icons, installer config
src/                 Svelte + TypeScript interface (components/, dialogs/, lib/)
src/locales/         translations (pt-BR.json), shared by the interface and the Rust code
packaging/           portable.txt for the portable zip
fuzz/                cargo-fuzz targets for the parsers, with seed inputs
docs/release-notes/  the text of each GitHub Release
```

## Ideas for later

- Auto-type: fill in the username, password and 2FA code in another app with a global hotkey.
- A browser extension that talks only to the local app (native messaging), still with no network access.
- File attachments.
- Offline breach check against a downloaded copy of the Have I Been Pwned password list.

## License

[MIT](LICENSE). The libraries PwMan is built with are listed with their licences in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
