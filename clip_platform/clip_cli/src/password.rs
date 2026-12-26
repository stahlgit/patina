use std::io::{self, IsTerminal};

use clip_core::domain::MasterPassword;

use crate::error::CliError;

/// Asks for the password of an existing database.
pub fn ask() -> Result<MasterPassword, CliError> {
    let password = read("Password: ")?;
    Ok(MasterPassword::new(password.into())?)
}

/// Asks for the password of a new database, twice when typed by a person.
pub fn ask_new() -> Result<MasterPassword, CliError> {
    let password = read("New password: ")?;
    if io::stdin().is_terminal() && read("Repeat password: ")? != password {
        return Err(CliError::PasswordMismatch);
    }
    Ok(MasterPassword::new(password.into())?)
}

fn read(prompt: &str) -> Result<String, CliError> {
    if io::stdin().is_terminal() {
        return rpassword::prompt_password(prompt).map_err(CliError::ReadPassword);
    }
    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .map_err(CliError::ReadPassword)?;
    let length = line.trim_end_matches(['\r', '\n']).len();
    line.truncate(length);
    Ok(line)
}
