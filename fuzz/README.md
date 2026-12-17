# Fuzzing PwMan's parsers

Everything PwMan reads from a file or from the clipboard goes through a parser, and these targets throw
random and mutated input at each of them with [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz)
(libFuzzer). A target fails on a panic, a hang, running out of memory, or a broken round trip.

| Target | What it reads | Extra checks |
|---|---|---|
| `vault_file` | A `.pwm` file: container JSON, version, header, key slots, payload encoding (everything before the slow Argon2 step) | - |
| `vault_contents` | The decrypted vault: entries, settings, folders | Saving and loading again changes nothing |
| `csv_import` | CSV exports from browsers and other password managers, in any encoding | Export → import keeps every entry |
| `otpauth` | 2FA setup codes: `otpauth://` links, Google Authenticator exports, bare keys | Every accepted code yields a 2FA code and survives PwMan's own link |
| `text_fields` | Recovery keys, dates, folders, tags, entry types | Normalizing twice changes nothing |

## Running

The targets need a nightly toolchain and cargo-fuzz (Linux or macOS):

```bash
rustup toolchain install nightly-2026-12-01 --profile minimal
cargo install cargo-fuzz --version 0.13.2 --locked
cd fuzz
cargo +nightly-2026-12-01 fuzz run csv_import corpus/csv_import seeds/csv_import -- -max_total_time=300
```

`seeds/` holds small, hand-made starting inputs (committed). libFuzzer stores what it learns in `corpus/`
and anything that fails in `artifacts/` (both ignored by git). To replay a failure:

```bash
cargo +nightly-2026-12-01 fuzz run csv_import artifacts/csv_import/crash-...
```

When a failure is fixed, copy its input into `seeds/<target>/` as a regression case.

CI (`.github/workflows/build.yml`, job `fuzz`) runs every target for a minute on each push.

## Found so far

- `text_fields`: a tag typed as `# #work` kept a `#` after cleaning, so cleaning it a second time gave a
  different tag. Fixed in `models::normalize_tags`; the input is `seeds/text_fields/regression-hash-space-tag`.
