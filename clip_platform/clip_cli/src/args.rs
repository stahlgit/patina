use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// Encrypted storage for values you often copy.
///
/// Password is asked for in the terminal, or read as the first line of standard
/// input when that is not a terminal.
#[derive(Debug, Parser)]
#[command(name = "patina", version)]
pub struct Args {
    /// Database file [default: patina/patina.db in the user data directory]
    #[arg(long, global = true, env = "PATINA_DB", value_name = "FILE")]
    pub db: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Create a new encrypted database
    Init,
    /// Create a folder, including missing parents
    Mkdir {
        /// Folder path, for example "job/client 1"
        folder: String,
    },
    /// Save a value
    Add {
        /// Value to save, taken from the clipboard when omitted
        ///
        /// Prefer the clipboard for secrets, arguments stay in shell history.
        text: Option<String>,
        /// Folder to save into [default: root]
        #[arg(short, long)]
        folder: Option<String>,
        /// Name of the value
        #[arg(short, long)]
        label: Option<String>,
    },
    /// List subfolders and numbered values of a folder
    Ls {
        /// Folder to list [default: root]
        folder: Option<String>,
    },
    /// Copy a value to the clipboard and hold it until something else is copied
    Copy {
        /// Number of the value as shown by ls
        number: usize,
        /// Folder holding the value [default: root]
        #[arg(short, long)]
        folder: Option<String>,
    },
}
