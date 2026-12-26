use arboard::{Clipboard, SetExtLinux};

use crate::{ClipboardBackend, ClipboardError};

/// [`ClipboardBackend`] for Linux, on both Wayland and X11.
pub struct ArboardClipboard {
    clipboard: Clipboard,
}

impl ArboardClipboard {
    /// Connects to the clipboard of the current desktop session.
    pub fn connect() -> Result<Self, ClipboardError> {
        let clipboard = Clipboard::new().map_err(ClipboardError::Connect)?;
        Ok(Self { clipboard })
    }
}

impl ClipboardBackend for ArboardClipboard {
    fn read_text(&mut self) -> Result<String, ClipboardError> {
        self.clipboard.get_text().map_err(ClipboardError::ReadText)
    }

    fn hold_text(&mut self, text: &str) -> Result<(), ClipboardError> {
        self.clipboard
            .set()
            .wait()
            .text(text)
            .map_err(ClipboardError::HoldText)
    }
}
