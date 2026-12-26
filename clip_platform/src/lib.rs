//! Access to the clipboard of the operating system.

mod arboard_backend;

pub use arboard_backend::ArboardClipboard;

/// Operating system clipboard.
pub trait ClipboardBackend {
    /// Returns text currently in the clipboard.
    fn read_text(&mut self) -> Result<String, ClipboardError>;

    /// Puts `text` into the clipboard and blocks until something else replaces it.
    ///
    /// Wayland serves clipboard content only while its owner is running, so
    /// a short-lived program has to stay alive.
    fn hold_text(&mut self, text: &str) -> Result<(), ClipboardError>;
}

/// Failure of a [`ClipboardBackend`] operation.
#[derive(Debug, thiserror::Error)]
pub enum ClipboardError {
    #[error("cannot connect to the system clipboard")]
    Connect(#[source] arboard::Error),
    #[error("cannot read text from the clipboard")]
    ReadText(#[source] arboard::Error),
    #[error("cannot put text into the clipboard")]
    HoldText(#[source] arboard::Error),
}
