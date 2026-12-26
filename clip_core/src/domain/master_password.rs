use secrecy::{ExposeSecret, SecretString};

use super::PasswordError;

/// Password that unlocks the stored data, valid by construction.
#[derive(Debug, Clone)]
pub struct MasterPassword(SecretString);

impl MasterPassword {
    /// Validates `value`, the only way to get a [`MasterPassword`].
    pub fn new(value: SecretString) -> Result<Self, PasswordError> {
        if value.expose_secret().is_empty() {
            return Err(PasswordError::Empty);
        }
        // NUL would cut the SQL short, and SQLite would then quote the password
        // in its error message.
        if value.expose_secret().contains('\0') {
            return Err(PasswordError::ContainsNul);
        }
        Ok(Self(value))
    }

    /// Returns the readable password, only for handing it to the encryption.
    pub(crate) fn expose(&self) -> &str {
        self.0.expose_secret()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_password_is_rejected() {
        assert_eq!(
            MasterPassword::new("".into()).unwrap_err(),
            PasswordError::Empty
        );
    }

    #[test]
    fn password_with_nul_is_rejected() {
        assert_eq!(
            MasterPassword::new("a\0b".into()).unwrap_err(),
            PasswordError::ContainsNul
        );
    }

    #[test]
    fn debug_output_hides_the_password() {
        let password = MasterPassword::new("secret-value".into()).unwrap();
        assert!(!format!("{password:?}").contains("secret-value"));
    }
}
