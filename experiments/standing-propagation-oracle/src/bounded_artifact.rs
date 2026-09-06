//! Size-bounded loading for every successor artifact class, with strict decoding for JSON.

use std::{
    error::Error,
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read},
    path::Path,
};

#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub const AUTHORIZATION_JSON_MAX_BYTES: usize = 64 * 1024;
/// Frozen seed-file cap accommodates a 64-byte secret plus one trailing newline.
pub const SEED_FILE_MAX_BYTES: usize = 65;
/// Legacy raw-oracle manifest read by `standing-oracle`; count ceilings live in `oracle.rs`.
pub const MANIFEST_JSON_MAX_BYTES: usize = 128 * 1024 * 1024;
pub const PREREGISTRATION_JSON_MAX_BYTES: usize = 512 * 1024;
pub const WORLD_JSON_MAX_BYTES: usize = 2 * 1024 * 1024;
pub const EXECUTION_JSON_MAX_BYTES: usize = 128 * 1024 * 1024;
/// A 40-cell report may contain all bounded row lineage without approaching this ceiling.
pub const REPORT_JSON_MAX_BYTES: usize = 128 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArtifactClass {
    Authorization,
    Seed,
    Manifest,
    Preregistration,
    World,
    Execution,
    Report,
}

impl ArtifactClass {
    pub const fn byte_cap(self) -> usize {
        match self {
            Self::Authorization => AUTHORIZATION_JSON_MAX_BYTES,
            Self::Seed => SEED_FILE_MAX_BYTES,
            Self::Manifest => MANIFEST_JSON_MAX_BYTES,
            Self::Preregistration => PREREGISTRATION_JSON_MAX_BYTES,
            Self::World => WORLD_JSON_MAX_BYTES,
            Self::Execution => EXECUTION_JSON_MAX_BYTES,
            Self::Report => REPORT_JSON_MAX_BYTES,
        }
    }
}

#[derive(Debug)]
pub enum BoundedArtifactError {
    TooLarge { class: ArtifactClass, cap: usize },
    Symlink,
    NotRegularFile,
    Io(io::Error),
    Json(serde_json::Error),
}

impl fmt::Display for BoundedArtifactError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { class, cap } => {
                write!(formatter, "{class:?} artifact exceeds exact {cap}-byte cap")
            }
            Self::Symlink => formatter.write_str("artifact path must not be a symbolic link"),
            Self::NotRegularFile => formatter.write_str("artifact path must be a regular file"),
            Self::Io(error) => write!(formatter, "artifact I/O failed: {error}"),
            Self::Json(error) => write!(formatter, "artifact JSON failed strict decoding: {error}"),
        }
    }
}

impl Error for BoundedArtifactError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Json(error) => Some(error),
            _ => None,
        }
    }
}

/// Decodes one complete JSON value after enforcing the frozen cap for its artifact class.
pub fn parse_bounded_json<T: DeserializeOwned>(
    bytes: &[u8],
    class: ArtifactClass,
) -> Result<T, BoundedArtifactError> {
    if bytes.len() > class.byte_cap() {
        return Err(BoundedArtifactError::TooLarge {
            class,
            cap: class.byte_cap(),
        });
    }
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let value = T::deserialize(&mut deserializer).map_err(BoundedArtifactError::Json)?;
    deserializer.end().map_err(BoundedArtifactError::Json)?;
    Ok(value)
}

/// Reads at most `cap + 1` bytes from a non-symlink regular file.
///
/// The pathname metadata check refuses an already-oversized artifact before allocating a read
/// buffer. The descriptor read remains capped as a race-safe backstop if the file grows.
pub fn load_bounded_bytes(
    path: impl AsRef<Path>,
    class: ArtifactClass,
) -> Result<Vec<u8>, BoundedArtifactError> {
    let path = path.as_ref();
    let path_metadata = fs::symlink_metadata(path).map_err(BoundedArtifactError::Io)?;
    if path_metadata.file_type().is_symlink() {
        return Err(BoundedArtifactError::Symlink);
    }
    if !path_metadata.file_type().is_file() {
        return Err(BoundedArtifactError::NotRegularFile);
    }
    if path_metadata.len() > class.byte_cap() as u64 {
        return Err(BoundedArtifactError::TooLarge {
            class,
            cap: class.byte_cap(),
        });
    }

    let file = open_readonly_no_follow(path).map_err(BoundedArtifactError::Io)?;
    let opened_metadata = file.metadata().map_err(BoundedArtifactError::Io)?;
    if !opened_metadata.file_type().is_file() {
        return Err(BoundedArtifactError::NotRegularFile);
    }
    #[cfg(unix)]
    if path_metadata.dev() != opened_metadata.dev() || path_metadata.ino() != opened_metadata.ino()
    {
        return Err(BoundedArtifactError::Io(io::Error::other(
            "artifact pathname changed while opening",
        )));
    }
    if opened_metadata.len() > class.byte_cap() as u64 {
        return Err(BoundedArtifactError::TooLarge {
            class,
            cap: class.byte_cap(),
        });
    }
    let cap = class.byte_cap();
    let read_limit = u64::try_from(cap)
        .expect("frozen artifact caps fit u64")
        .saturating_add(1);
    let initial_capacity = usize::try_from(opened_metadata.len().min(cap as u64))
        .expect("bounded artifact length fits usize");
    let mut bytes = Vec::with_capacity(initial_capacity);
    file.take(read_limit)
        .read_to_end(&mut bytes)
        .map_err(BoundedArtifactError::Io)?;
    if bytes.len() > cap {
        return Err(BoundedArtifactError::TooLarge { class, cap });
    }
    Ok(bytes)
}

/// Bounded regular-file loading followed by strict decoding of one complete JSON value.
pub fn load_bounded_json<T: DeserializeOwned>(
    path: impl AsRef<Path>,
    class: ArtifactClass,
) -> Result<T, BoundedArtifactError> {
    let bytes = load_bounded_bytes(path, class)?;
    parse_bounded_json(&bytes, class)
}

fn open_readonly_no_follow(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    // O_NOFOLLOW values from the target OS ABI. create/open is still followed by a descriptor
    // identity comparison, which catches regular-file substitution between metadata and open.
    #[cfg(target_os = "linux")]
    options.custom_flags(0x20_000);
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    options.custom_flags(0x100);
    options.open(path)
}
