# Third-party notices

PwMan itself is released under the [MIT License](LICENSE). It is built with, and its installer contains,
the following software, fonts and data.

## Data and fonts shipped with the app

**EFF Large Wordlist** (`crates/pwman-core/assets/eff_large_wordlist.txt`), © Electronic Frontier
Foundation, licensed under [CC BY 3.0 US](https://creativecommons.org/licenses/by/3.0/us/). Source:
<https://www.eff.org/dice>. Used unmodified (dice-roll numbers removed) for passphrase generation.

**Inter** (variable), © The Inter Project Authors, and **JetBrains Mono** (variable), © The JetBrains Mono
Project Authors, both licensed under the [SIL Open Font License 1.1](https://openfontlicense.org/), packaged
by [Fontsource](https://fontsource.org/).

## Libraries

| Component | Used for | License |
|---|---|---|
| [Tauri](https://tauri.app) 2 and the dialog, opener, single-instance and window-state plugins | App window, IPC, file dialogs | Apache-2.0 OR MIT |
| [Svelte](https://svelte.dev) 5 | User interface | MIT |
| [RustCrypto](https://github.com/RustCrypto) `aes-gcm`, `argon2`, `hmac`, `sha1`, `sha2` | Encryption, key derivation, 2FA codes | Apache-2.0 OR MIT |
| [zxcvbn](https://github.com/shssoichiro/zxcvbn-rs) (Rust port) | Password guessability | MIT |
| [rqrr](https://github.com/WanzenBug/rqrr) | Reading 2FA QR codes | (MIT OR Apache-2.0) AND ISC |
| [qrcode](https://github.com/kennytm/qrcode-rust) | Wi-Fi join QR codes | MIT OR Apache-2.0 |
| [image](https://github.com/image-rs/image) | Decoding QR code images | MIT OR Apache-2.0 |
| [arboard](https://github.com/1Password/arboard) | Clipboard | MIT OR Apache-2.0 |
| [windows](https://github.com/microsoft/windows-rs) | Screen capture, Win+L detection | MIT OR Apache-2.0 |
| [csv](https://github.com/BurntSushi/rust-csv) | CSV import/export | Unlicense OR MIT |
| [encoding_rs](https://github.com/hsivonen/encoding_rs) | Reading CSV files in other encodings | (Apache-2.0 OR MIT) AND BSD-3-Clause |
| [unicode-normalization](https://github.com/unicode-rs/unicode-normalization) | Normalizing passwords | (MIT OR Apache-2.0) AND Unicode-3.0 |
| `getrandom`, `zeroize`, `serde`, `serde_json`, `base64`, `time`, `uuid`, `url`, `dirs`, `thiserror` | Randomness, wiping secrets, file format, utilities | MIT OR Apache-2.0 |

The full list of Rust crates (including indirect dependencies) and their licenses is in `Cargo.lock`;
`cargo metadata` prints each crate's license. npm packages used to build the UI are listed in
`package-lock.json`. The fuzz targets in `fuzz/` (not shipped) also use
[libFuzzer](https://llvm.org/docs/LibFuzzer.html) via `libfuzzer-sys` (MIT OR Apache-2.0, with LLVM's
Apache-2.0 WITH LLVM-exception).

The [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) that draws
the window is part of Windows and is not shipped with PwMan.
