//! `pwman --self-test report.txt`: checks the installed app end to end and exits.
//!
//! Runs the core checks in Rust, then waits for the web UI to run its own checks through
//! the real IPC bridge (create/unlock/save/lock a vault). Writes a plain-text report and
//! exits with code 0 (all passed) or 1. Uses a temporary data folder, never the real vault.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pwman_core::crypto::KdfParams;
use pwman_core::generator::{GeneratorOptions, PassphraseOptions, generate_passphrase, generate_password};
use pwman_core::models::{Entry, TotpConfig};
use pwman_core::{Vault, csv_io, strength, totp};
use tauri::AppHandle;

pub struct SelfTest {
    report_path: PathBuf,
    data_dir: PathBuf,
    ui: Mutex<Option<(bool, String)>>,
}

/// Parse `--self-test <path>`. Points PWMAN_HOME at a temporary folder.
pub fn from_args() -> Option<Arc<SelfTest>> {
    let args: Vec<String> = std::env::args().collect();
    let pos = args.iter().position(|a| a == "--self-test")?;
    let report_path = args.get(pos + 1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("pwman-self-test.txt"));
    let data_dir = std::env::temp_dir().join(format!("pwman-self-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data_dir);
    // SAFETY: called at the start of main, before any other thread exists.
    unsafe { std::env::set_var("PWMAN_HOME", &data_dir) };
    Some(Arc::new(SelfTest { report_path, data_dir, ui: Mutex::new(None) }))
}

impl SelfTest {
    pub fn ui_result(&self, ok: bool, details: String) {
        *self.ui.lock().unwrap_or_else(|e| e.into_inner()) = Some((ok, details));
    }

    fn wait_for_ui(&self, timeout: Duration) -> Option<(bool, String)> {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if let Some(r) = self.ui.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                return Some(r);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        None
    }
}

type Check = Result<String, String>;
type CheckFn = Box<dyn Fn() -> Check>;

fn check_vault(dir: &std::path::Path) -> Check {
    let path = dir.join("check.pwm");
    let start = Instant::now();
    let (mut vault, recovery) =
        Vault::create(&path, "self-test password", &KdfParams::default()).map_err(|e| e.to_string())?;
    vault.add(Entry {
        password: "s3cret!".into(),
        totp: Some(TotpConfig::new("JBSWY3DPEHPK3PXP")),
        ..Entry::new("Example")
    });
    vault.save().map_err(|e| e.to_string())?;
    drop(vault);
    let created = start.elapsed();
    let start = Instant::now();
    let reopened = Vault::unlock(&path, "self-test password").map_err(|e| e.to_string())?;
    let unlock_time = start.elapsed();
    if reopened.entries.first().map(|e| e.password.as_str()) != Some("s3cret!") {
        return Err("entry did not round-trip".into());
    }
    if Vault::unlock(&path, "wrong password").is_ok() {
        return Err("wrong password accepted".into());
    }
    Vault::unlock_with_recovery_key(&path, &recovery).map_err(|e| format!("recovery key: {e}"))?;
    let raw = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    if raw.contains("s3cret!") || raw.contains("Example") {
        return Err("plaintext found in the vault file".into());
    }
    Ok(format!("create {} ms, unlock {} ms", created.as_millis(), unlock_time.as_millis()))
}

/// Merge a second copy of a vault (as if from another computer) into the first.
fn check_merge(dir: &std::path::Path) -> Check {
    let desktop_path = dir.join("desktop.pwm");
    let laptop_path = dir.join("laptop.pwm");
    let (mut desktop, _) =
        Vault::create(&desktop_path, "self-test password", &KdfParams::default()).map_err(|e| e.to_string())?;
    desktop.add(Entry::new("Shared"));
    desktop.save().map_err(|e| e.to_string())?;
    desktop.save_copy(&laptop_path).map_err(|e| e.to_string())?;
    let mut laptop = Vault::unlock(&laptop_path, "self-test password").map_err(|e| e.to_string())?;
    laptop.add(Entry::new("Laptop only"));
    let summary = desktop.merge_from(&laptop.entries, &laptop.folders);
    if summary.added != ["Laptop only"] || summary.unchanged != 1 || desktop.entries.len() != 2 {
        return Err(format!("unexpected result {summary:?}"));
    }
    Ok("1 added, 1 unchanged".into())
}

fn check_totp() -> Check {
    let cfg = TotpConfig { digits: 8, ..TotpConfig::new("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ") };
    let code = totp::generate_at(&cfg, 59)?;
    if code != "94287082" {
        return Err(format!("RFC 6238 vector gave {code}"));
    }
    Ok("RFC 6238 vector".into())
}

fn check_generator() -> Check {
    let pw = generate_password(&GeneratorOptions::default())?;
    let label = strength::evaluate_password(&pw).label;
    if pw.chars().count() != 20 || label != "Strong" {
        return Err(format!("generated password rated {label}"));
    }
    let phrase = generate_passphrase(&PassphraseOptions::default())?;
    if phrase.split('-').count() != 5 {
        return Err("passphrase has the wrong number of words".into());
    }
    let weak = strength::evaluate_password("password").label;
    if weak != "Very weak" {
        return Err(format!("'password' rated {weak}"));
    }
    Ok("password, passphrase, strength".into())
}

fn check_csv() -> Check {
    let entries = vec![Entry { username: "alex".into(), password: "p,\"q\"".into(), ..Entry::new("Site") }];
    let again = csv_io::parse_csv_text(&csv_io::export_csv_text(&entries))?.entries;
    if again.len() != 1 || again[0].password != "p,\"q\"" {
        return Err("CSV round trip failed".into());
    }
    Ok("export/import round trip".into())
}

fn check_qr() -> Check {
    let found = crate::qr::decode_image_bytes(crate::qr::SELFTEST_QR)?;
    let cfg = found.first().ok_or("no QR code found").and_then(|t| totp::parse_any(t).map_err(|_| "not a 2FA code"))?;
    if cfg[0].issuer != "PwMan" {
        return Err("wrong QR content".into());
    }
    Ok("decoded test image".into())
}

pub fn start(app: AppHandle, test: Arc<SelfTest>) {
    std::thread::spawn(move || {
        let _ = std::fs::create_dir_all(&test.data_dir);
        let data_dir = test.data_dir.clone();
        let merge_dir = test.data_dir.clone();
        let mut lines = Vec::new();
        let mut all_ok = true;
        lines.push(match pwman_core::config::portable_root() {
            Some(root) => format!("INFO portable: yes, data in {}", root.join("Data").display()),
            None => "INFO portable: no".into(),
        });
        let checks: [(&str, CheckFn); 6] = [
            ("vault", Box::new(move || check_vault(&data_dir))),
            ("merge", Box::new(move || check_merge(&merge_dir))),
            ("totp", Box::new(check_totp)),
            ("generator", Box::new(check_generator)),
            ("csv", Box::new(check_csv)),
            ("qr", Box::new(check_qr)),
        ];
        for (name, check) in checks.iter() {
            match check() {
                Ok(info) => lines.push(format!("PASS {name}: {info}")),
                Err(e) => {
                    all_ok = false;
                    lines.push(format!("FAIL {name}: {e}"));
                }
            }
        }
        match crate::platform::capture_screen() {
            Ok((w, h, _)) => lines.push(format!("INFO screen capture: {w}x{h}")),
            Err(e) => lines.push(format!("INFO screen capture: {e}")),
        }
        match test.wait_for_ui(Duration::from_secs(120)) {
            Some((ok, details)) => {
                // The UI reports one "PASS ui ..." / "FAIL ui ..." line per step.
                all_ok &= ok;
                lines.extend(details.lines().map(str::to_string));
                if !ok && !details.contains("FAIL") {
                    lines.push("FAIL ui: the UI checks failed".into());
                }
            }
            None => {
                all_ok = false;
                lines.push("FAIL ui: the window did not report back within 120 s".into());
            }
        }
        lines.push(format!("RESULT {}", if all_ok { "PASS" } else { "FAIL" }));
        let report = format!("PwMan {} self-test\r\n{}\r\n", env!("CARGO_PKG_VERSION"), lines.join("\r\n"));
        let _ = std::fs::write(&test.report_path, report);
        let _ = std::fs::remove_dir_all(&test.data_dir);
        let code = if all_ok { 0 } else { 1 };
        app.exit(code);
        std::thread::sleep(Duration::from_secs(5));
        std::process::exit(code);
    });
}
