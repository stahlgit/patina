/// Clipboard content held by an [`Entry`](super::Entry).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payload {
    Text(String),
}
