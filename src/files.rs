//! The one place where compliance-site reaches the file system (BASE-5).
//!
//! clippy.toml refuses every function that opens, reads, writes, moves,
//! removes or inspects a path outside this module. Other code takes a file,
//! a directory listing or a temporary directory from these functions, and
//! reads and writes through that value.

use std::fs::{File, Metadata, OpenOptions, ReadDir};
use std::io::{self, Write as _};
use std::path::Path;

use tempfile::TempDir;

/// Opens the file at `path` to read.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/files.rs is the one module that opens a file"
)]
pub(crate) fn open(path: &Path) -> io::Result<File> {
    File::open(path)
}

/// Reads the file at `path` as UTF-8 text.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/files.rs is the one module that reads a file"
)]
pub(crate) fn read_to_string(path: &Path) -> io::Result<String> {
    std::fs::read_to_string(path)
}

/// Opens the file at `path` to read and write, creating it when it does not
/// exist and leaving its bytes as they are, so it can be locked.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/files.rs is the one module that opens a file"
)]
pub(crate) fn open_lock_file(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

/// Creates the directory `path` and every missing parent.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/files.rs is the one module that creates a directory"
)]
pub(crate) fn create_dir_all(path: &Path) -> io::Result<()> {
    std::fs::create_dir_all(path)
}

/// Lists the entries of the directory `path`.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/files.rs is the one module that lists a directory"
)]
pub(crate) fn read_dir(path: &Path) -> io::Result<ReadDir> {
    std::fs::read_dir(path)
}

/// Returns the metadata of `path` itself, without following a symbolic
/// link.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/files.rs is the one module that inspects a path"
)]
pub(crate) fn symlink_metadata(path: &Path) -> io::Result<Metadata> {
    std::fs::symlink_metadata(path)
}

/// Whether `path` is a file, following a symbolic link.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/files.rs is the one module that inspects a path"
)]
pub(crate) fn is_file(path: &Path) -> bool {
    path.is_file()
}

/// Moves `from` to `to`, replacing a file at `to`.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/files.rs is the one module that moves a file"
)]
pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::rename(from, to)
}

/// Removes the file at `path`.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/files.rs is the one module that removes a file"
)]
pub(crate) fn remove_file(path: &Path) -> io::Result<()> {
    std::fs::remove_file(path)
}

/// Removes the directory at `path` and everything in it.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/files.rs is the one module that removes a directory"
)]
pub(crate) fn remove_dir_all(path: &Path) -> io::Result<()> {
    std::fs::remove_dir_all(path)
}

/// Creates a temporary directory in `dir` whose name starts with `prefix`,
/// removed when the returned value is dropped.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/files.rs is the one module that creates a temporary directory"
)]
pub(crate) fn temporary_dir_in(dir: &Path, prefix: &str) -> io::Result<TempDir> {
    tempfile::Builder::new().prefix(prefix).tempdir_in(dir)
}

/// Writes `bytes` to `path` through a temporary file in `dir` whose name
/// starts with `prefix`, synced and then renamed over the old file only once
/// it is whole, so a reader never sees half a file.
#[expect(
    clippy::disallowed_methods,
    reason = "BASE-5: src/files.rs is the one module that writes a file"
)]
pub(crate) fn write_whole(dir: &Path, prefix: &str, path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut temporary = tempfile::Builder::new().prefix(prefix).tempfile_in(dir)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path).map_err(|error| error.error)?;
    Ok(())
}
