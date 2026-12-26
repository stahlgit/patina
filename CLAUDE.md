# Patina

## Errors

Every error must show exactly where it came from. Knowing only that it came from this crate is not enough: the message and its source chain must tell the reader which operation failed, on what, and why.

- Name the failed operation in the variant and in the message, for example `cannot create database file at {path}`. Generic messages such as `database error` are not acceptable.
- Carry the context needed to find the cause as typed fields: path, id, found and expected value. Never put passwords or stored user content in an error.
- Keep the underlying error as `#[source]`. Never drop it or flatten it to a string.
- Use `#[from]` and `#[error(transparent)]` only when the wrapped error already identifies the failed operation. When several operations can return the same foreign error (`rusqlite::Error`, `std::io::Error`), give each its own variant or an operation field, and attach it with `map_err`.
