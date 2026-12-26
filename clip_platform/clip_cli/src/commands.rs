use std::io::{self, Write};

use clip_core::{
    domain::{Entry, FolderTree, Payload},
    repository::Repository,
    service::ClipService,
};
use uuid::Uuid;

use crate::error::CliError;

const PREVIEW_CHARS: usize = 40;

/// Creates every missing folder on `path`.
pub fn mkdir<R: Repository>(service: &mut ClipService<R>, path: &str) -> Result<(), CliError> {
    let mut current = None;
    for name in names(path) {
        current = match child(service.tree(), current, name) {
            Some(id) => Some(id),
            None => Some(service.create_folder(current, name)?),
        };
    }
    if current.is_none() {
        return Err(CliError::EmptyFolderPath);
    }
    Ok(())
}

/// Writes subfolders of `folder_id` and then its numbered values.
pub fn ls<R: Repository>(
    service: &ClipService<R>,
    folder_id: Option<Uuid>,
    out: &mut impl Write,
) -> Result<(), CliError> {
    let entries = service.entries_in(folder_id)?;
    write_list(service.tree(), folder_id, &entries, out).map_err(CliError::WriteList)
}

/// Returns text of the value that [`ls`] shows under `number`.
pub fn text_of<R: Repository>(
    service: &ClipService<R>,
    folder_id: Option<Uuid>,
    number: usize,
) -> Result<String, CliError> {
    let mut entries = service.entries_in(folder_id)?;
    let count = entries.len();
    if !(1..=count).contains(&number) {
        return Err(CliError::EntryNotFound {
            number,
            folder_id,
            count,
        });
    }
    let Payload::Text(text) = entries.swap_remove(number - 1).payload;
    Ok(text)
}

/// Finds the folder at `path` such as `job/client 1`, no path is root.
pub fn find_folder(tree: &FolderTree, path: Option<&str>) -> Result<Option<Uuid>, CliError> {
    let mut current = None;
    for name in names(path.unwrap_or_default()) {
        let id = child(tree, current, name).ok_or_else(|| CliError::FolderNotFound {
            name: name.to_owned(),
            parent_id: current,
        })?;
        current = Some(id);
    }
    Ok(current)
}

fn names(path: &str) -> impl Iterator<Item = &str> {
    path.split('/').filter(|name| !name.is_empty())
}

fn child(tree: &FolderTree, parent: Option<Uuid>, name: &str) -> Option<Uuid> {
    tree.children(parent)
        .find(|folder| folder.name == name)
        .map(|folder| folder.id)
}

fn write_list(
    tree: &FolderTree,
    folder_id: Option<Uuid>,
    entries: &[Entry],
    out: &mut impl Write,
) -> io::Result<()> {
    for folder in tree.children(folder_id) {
        writeln!(out, "{}/", printable(&folder.name))?;
    }
    for (index, entry) in entries.iter().enumerate() {
        let title = match &entry.label {
            Some(label) => printable(label),
            None => preview(&entry.payload),
        };
        writeln!(out, "{:>3}  {title}", index + 1)?;
    }
    Ok(())
}

/// Returns the beginning of `payload` on a single line.
fn preview(payload: &Payload) -> String {
    let Payload::Text(text) = payload;
    let text = text.trim();
    let mut preview: String = text.chars().take(PREVIEW_CHARS).collect();
    if preview.len() < text.len() {
        preview.push('…');
    }
    printable(&preview)
}

/// Replaces control characters, which could otherwise control the terminal.
fn printable(text: &str) -> String {
    text.replace(char::is_control, " ")
}

#[cfg(test)]
mod tests {
    use clip_core::repository::SqliteRepository;

    use super::*;

    fn service() -> ClipService<SqliteRepository> {
        ClipService::load(SqliteRepository::open_in_memory().unwrap()).unwrap()
    }

    fn add(
        service: &mut ClipService<SqliteRepository>,
        folder: Option<Uuid>,
        label: Option<&str>,
        text: &str,
    ) {
        let payload = Payload::Text(text.to_owned());
        service
            .add_entry(folder, label.map(str::to_owned), payload)
            .unwrap();
    }

    fn list(service: &ClipService<SqliteRepository>, folder: Option<Uuid>) -> String {
        let mut out = Vec::new();
        ls(service, folder, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn mkdir_creates_missing_parents_once() {
        let mut service = service();
        mkdir(&mut service, "job/client 1").unwrap();
        mkdir(&mut service, "job/client 2").unwrap();
        let job = find_folder(service.tree(), Some("job")).unwrap();
        assert_eq!(list(&service, None), "job/\n");
        assert_eq!(list(&service, job), "client 1/\nclient 2/\n");
    }

    #[test]
    fn mkdir_without_name_is_rejected() {
        assert!(matches!(
            mkdir(&mut service(), "/"),
            Err(CliError::EmptyFolderPath)
        ));
    }

    #[test]
    fn unknown_folder_error_names_the_missing_part() {
        let mut service = service();
        mkdir(&mut service, "job").unwrap();
        let job = find_folder(service.tree(), Some("job")).unwrap();
        assert!(matches!(
            find_folder(service.tree(), Some("job/clinet")),
            Err(CliError::FolderNotFound { name, parent_id }) if name == "clinet" && parent_id == job
        ));
    }

    #[test]
    fn ls_shows_label_or_shortened_text() {
        let mut service = service();
        add(&mut service, None, Some("e-mail"), "hidden");
        add(&mut service, None, None, "two\nlines\u{1b}[31m");
        add(&mut service, None, None, &"é".repeat(41));
        let expected = format!(
            "  1  e-mail\n  2  two lines [31m\n  3  {}…\n",
            "é".repeat(40)
        );
        assert_eq!(list(&service, None), expected);
    }

    #[test]
    fn text_of_uses_numbers_from_ls() {
        let mut service = service();
        add(&mut service, None, None, "first");
        add(&mut service, None, None, "second\n");
        assert_eq!(text_of(&service, None, 2).unwrap(), "second\n");
        for number in [0, 3] {
            assert!(matches!(
                text_of(&service, None, number),
                Err(CliError::EntryNotFound { count: 2, .. })
            ));
        }
    }
}
