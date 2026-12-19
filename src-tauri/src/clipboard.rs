//! Clipboard with automatic clearing.
//!
//! Secrets are copied with the Windows flags that keep them out of clipboard history and
//! cloud sync, and are cleared after the configured delay - but only if the clipboard
//! still holds what PwMan put there.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use pwman_core::tr;
use sha2::{Digest, Sha256};

#[derive(Default)]
struct Inner {
    clipboard: Option<arboard::Clipboard>,
    /// Hash of the secret we last copied (never the secret itself).
    ours: Option<[u8; 32]>,
    generation: u64,
}

#[derive(Clone, Default)]
pub struct ClipboardManager {
    inner: Arc<Mutex<Inner>>,
}

fn digest(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

impl Inner {
    fn board(&mut self) -> Result<&mut arboard::Clipboard, String> {
        if self.clipboard.is_none() {
            self.clipboard =
                Some(arboard::Clipboard::new().map_err(|e| tr!("The clipboard is not available: {error}", error = e))?);
        }
        Ok(self.clipboard.as_mut().expect("just created"))
    }
}

impl ClipboardManager {
    /// Copy `text`. Secrets are cleared after `clear_after` (if non-zero).
    pub fn copy(&self, text: &str, secret: bool, clear_after: Duration) -> Result<(), String> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let board = inner.board()?;
        #[cfg(windows)]
        let result = {
            use arboard::SetExtWindows;
            if secret {
                board.set().exclude_from_history().exclude_from_cloud().exclude_from_monitoring().text(text)
            } else {
                board.set().text(text)
            }
        };
        #[cfg(not(windows))]
        let result = board.set().text(text);
        result.map_err(|e| tr!("Couldn't copy to the clipboard: {error}", error = e))?;
        inner.generation += 1;
        inner.ours = secret.then(|| digest(text));
        if secret && !clear_after.is_zero() {
            let generation = inner.generation;
            let this = self.clone();
            std::thread::spawn(move || {
                std::thread::sleep(clear_after);
                this.clear_if_ours_generation(Some(generation));
            });
        }
        Ok(())
    }

    fn clear_if_ours_generation(&self, generation: Option<u64>) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if generation.is_some_and(|g| g != inner.generation) {
            return; // something newer was copied since
        }
        let Some(ours) = inner.ours else { return };
        let Ok(board) = inner.board() else { return };
        let still_ours = board.get_text().map(|t| digest(&t) == ours).unwrap_or(false);
        if still_ours {
            let _ = board.clear();
        }
        inner.ours = None;
    }

    /// Clear the clipboard if it still holds a secret PwMan copied (on lock and exit).
    pub fn clear_if_ours(&self) {
        self.clear_if_ours_generation(None);
    }

    /// Read an image from the clipboard as RGBA pixels.
    pub fn image(&self) -> Result<Option<(usize, usize, Vec<u8>)>, String> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let board = inner.board()?;
        match board.get_image() {
            Ok(img) => Ok(Some((img.width, img.height, img.bytes.into_owned()))),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(e) => Err(tr!("Couldn't read the clipboard: {error}", error = e)),
        }
    }
}
