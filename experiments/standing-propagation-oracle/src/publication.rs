//! Descriptor-relative file publication that never follows a symlink.
//!
//! Every directory in the path is opened with `O_NOFOLLOW`, and a new file is created
//! exclusively relative to the opened directory descriptor, so a path swapped after the open
//! cannot redirect the write.

use std::{
    ffi::OsStr,
    fs::File,
    path::{Component, Path},
};

use rustix::{
    fd::OwnedFd,
    fs::{self, Mode, OFlags},
    io::Errno,
};
use thiserror::Error;

const MAX_BASENAME_BYTES: usize = 255;

#[derive(Debug, Error)]
pub enum PublicationError {
    #[error("publication path or payload refused")]
    Invalid,
    #[error("publication I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("local publication reached an ambiguous durability state")]
    LocalCommitAmbiguous,
}

/// Opens a directory without following any symlink in its path.
pub struct PublicationDirectory {
    fd: OwnedFd,
}

impl PublicationDirectory {
    pub fn open_no_follow(path: &Path) -> Result<Self, PublicationError> {
        let mut components = path.components().peekable();
        let mut current = match components.peek() {
            Some(Component::RootDir) => {
                components.next();
                open_directory(fs::CWD, Path::new("/"))?
            }
            Some(Component::CurDir) => {
                components.next();
                open_directory(fs::CWD, Path::new("."))?
            }
            Some(Component::Normal(_)) => open_directory(fs::CWD, Path::new("."))?,
            _ => return Err(PublicationError::Invalid),
        };
        for component in components {
            let Component::Normal(name) = component else {
                return Err(PublicationError::Invalid);
            };
            current = open_directory(&current, Path::new(name))?;
        }
        Ok(Self { fd: current })
    }

    /// Exclusively create a regular file relative to this directory without following a final symlink.
    pub(crate) fn create_exclusive_file(&self, name: &OsStr) -> Result<File, PublicationError> {
        validate_basename(name)?;
        let flags =
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let fd = fs::openat(&self.fd, Path::new(name), flags, Mode::RUSR | Mode::WUSR)
            .map_err(io_error)?;
        Ok(File::from(fd))
    }

    /// Synchronize the directory so a newly created name is durable on POSIX filesystems.
    pub(crate) fn sync_directory(&self) -> Result<(), PublicationError> {
        fs::fsync(&self.fd)
            .map_err(io_error)
            .map_err(|_| PublicationError::LocalCommitAmbiguous)
    }
}

fn open_directory<Fd: std::os::fd::AsFd>(
    parent: Fd,
    name: &Path,
) -> Result<OwnedFd, PublicationError> {
    fs::openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(io_error)
    .map_err(Into::into)
}

fn validate_basename(name: &OsStr) -> Result<(), PublicationError> {
    let path = Path::new(name);
    let mut components = path.components();
    let valid = matches!(components.next(), Some(Component::Normal(_)))
        && components.next().is_none()
        && !name.is_empty()
        && name.as_encoded_bytes().len() <= MAX_BASENAME_BYTES;
    valid.then_some(()).ok_or(PublicationError::Invalid)
}

fn io_error(error: Errno) -> std::io::Error {
    std::io::Error::from_raw_os_error(error.raw_os_error())
}

#[cfg(test)]
mod tests {
    use std::{
        fs as stdfs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::*;

    struct TempDirectory(PathBuf);

    impl TempDirectory {
        fn new(label: &str) -> Self {
            let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "ratahq-publication-{label}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            stdfs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = stdfs::remove_dir_all(&self.0);
        }
    }

    #[cfg(unix)]
    #[test]
    fn directory_walk_and_final_open_refuse_symlinks() {
        use std::os::unix::fs::symlink;

        let root = TempDirectory::new("symlink");
        let real = root.0.join("real");
        stdfs::create_dir(&real).unwrap();
        let alias = root.0.join("alias");
        symlink(&real, &alias).unwrap();
        assert!(PublicationDirectory::open_no_follow(&alias).is_err());

        let directory = PublicationDirectory::open_no_follow(&real).unwrap();
        stdfs::write(real.join("target"), b"target").unwrap();
        symlink(real.join("target"), real.join("result.json")).unwrap();
        assert!(
            directory
                .create_exclusive_file(OsStr::new("result.json"))
                .is_err()
        );
        assert_eq!(stdfs::read(real.join("target")).unwrap(), b"target");
    }

    #[test]
    fn exclusive_create_refuses_an_existing_name_and_a_path_like_name() {
        let temp = TempDirectory::new("exclusive");
        let directory = PublicationDirectory::open_no_follow(&temp.0).unwrap();
        directory
            .create_exclusive_file(OsStr::new("marker"))
            .unwrap();
        directory.sync_directory().unwrap();
        assert!(matches!(
            directory.create_exclusive_file(OsStr::new("marker")),
            Err(PublicationError::Io(error)) if error.kind() == std::io::ErrorKind::AlreadyExists
        ));
        assert!(matches!(
            directory.create_exclusive_file(OsStr::new("../escape")),
            Err(PublicationError::Invalid)
        ));
    }
}
