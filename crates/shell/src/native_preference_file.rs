use std::{
    fs::{self, File},
    io::{self, ErrorKind, Read as _, Write as _},
    path::{Path, PathBuf},
};

use directories::BaseDirs;
use tempfile::NamedTempFile;

pub(crate) fn preferences_directory() -> Option<PathBuf> {
    BaseDirs::new().map(|dirs| dirs.config_dir().join("matrix-workspace-client"))
}

pub(crate) fn read_value(path: &Path) -> io::Result<Option<String>> {
    read_bounded_value(path, 32)
}

pub(crate) fn read_bounded_value(path: &Path, max_bytes: u64) -> io::Result<Option<String>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut value = String::new();
    file.take(max_bytes + 1).read_to_string(&mut value)?;
    if value.len() as u64 > max_bytes {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "preference value exceeds the storage limit",
        ));
    }
    Ok(Some(value))
}

pub(crate) fn write_value(path: &Path, value: &str) -> io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("preference has no directory"))?;
    fs::create_dir_all(directory)?;
    let mut staged = NamedTempFile::new_in(directory)?;
    staged.write_all(value.as_bytes())?;
    // Keep an earlier valid preference if a save fails before replacement.
    staged.as_file().sync_all()?;
    staged.persist(path)?;
    Ok(())
}
