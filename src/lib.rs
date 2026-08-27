mod manifest_json;
mod sha256;

use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    fs::{self, File},
    io::{self, Read},
    path::{Component, Path},
};

use sha256::{hex_digest, Sha256};

const FORMAT_VERSION: u8 = 1;
const ALGORITHM: &str = "sha256";
const IGNORED_DIRECTORIES: [&str; 3] = [".git", "node_modules", "target"];

pub type Result<T> = std::result::Result<T, SentinelError>;

#[derive(Debug)]
pub enum SentinelError {
    InvalidRoot(String),
    InvalidPath(String),
    Manifest(String),
    Io {
        action: &'static str,
        source: io::Error,
    },
}

impl fmt::Display for SentinelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRoot(message) => write!(formatter, "invalid artifact root: {message}"),
            Self::InvalidPath(message) => write!(formatter, "invalid artifact path: {message}"),
            Self::Manifest(message) => write!(formatter, "invalid manifest: {message}"),
            Self::Io { action, source } => write!(formatter, "could not {action}: {source}"),
        }
    }
}

impl Error for SentinelError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRecord {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub format: u8,
    pub algorithm: String,
    pub files: Vec<FileRecord>,
}

impl Manifest {
    pub fn to_json(&self) -> String {
        manifest_json::to_json(self)
    }

    pub fn from_json(input: &str) -> Result<Self> {
        manifest_json::from_json(input)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriftKind {
    Missing,
    Modified,
    Unexpected,
}

impl DriftKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Modified => "modified",
            Self::Unexpected => "unexpected",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drift {
    pub kind: DriftKind,
    pub path: String,
    pub expected: Option<FileRecord>,
    pub observed: Option<FileRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerificationReport {
    pub checked_files: usize,
    pub drifts: Vec<Drift>,
}

impl VerificationReport {
    pub fn is_clean(&self) -> bool {
        self.drifts.is_empty()
    }
}

pub fn capture_manifest(root: &Path) -> Result<Manifest> {
    let metadata = fs::symlink_metadata(root).map_err(|source| SentinelError::Io {
        action: "read artifact root metadata",
        source,
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(SentinelError::InvalidRoot(
            "expected an existing non-symlink directory".to_owned(),
        ));
    }

    let mut files = Vec::new();
    collect_files(root, root, &mut files)?;
    files.sort_by(|left, right| left.path.cmp(&right.path));

    Ok(Manifest {
        format: FORMAT_VERSION,
        algorithm: ALGORITHM.to_owned(),
        files,
    })
}

pub fn verify_manifest(root: &Path, manifest: &Manifest) -> Result<VerificationReport> {
    validate_manifest(manifest)?;
    let current = capture_manifest(root)?;
    let expected_by_path: BTreeMap<&str, &FileRecord> = manifest
        .files
        .iter()
        .map(|record| (record.path.as_str(), record))
        .collect();
    let current_by_path: BTreeMap<&str, &FileRecord> = current
        .files
        .iter()
        .map(|record| (record.path.as_str(), record))
        .collect();
    let mut drifts = Vec::new();

    for expected in &manifest.files {
        match current_by_path.get(expected.path.as_str()) {
            None => drifts.push(Drift {
                kind: DriftKind::Missing,
                path: expected.path.clone(),
                expected: Some(expected.clone()),
                observed: None,
            }),
            Some(observed)
                if observed.bytes != expected.bytes || observed.sha256 != expected.sha256 =>
            {
                drifts.push(Drift {
                    kind: DriftKind::Modified,
                    path: expected.path.clone(),
                    expected: Some(expected.clone()),
                    observed: Some((*observed).clone()),
                });
            }
            Some(_) => {}
        }
    }

    for observed in &current.files {
        if !expected_by_path.contains_key(observed.path.as_str()) {
            drifts.push(Drift {
                kind: DriftKind::Unexpected,
                path: observed.path.clone(),
                expected: None,
                observed: Some(observed.clone()),
            });
        }
    }

    Ok(VerificationReport {
        checked_files: manifest.files.len(),
        drifts,
    })
}

fn collect_files(root: &Path, current: &Path, files: &mut Vec<FileRecord>) -> Result<()> {
    let entries = fs::read_dir(current).map_err(|source| SentinelError::Io {
        action: "read artifact directory",
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| SentinelError::Io {
            action: "read artifact directory entry",
            source,
        })?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).map_err(|source| SentinelError::Io {
            action: "read artifact entry metadata",
            source,
        })?;

        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            let name = entry.file_name();
            let name = name.to_str().ok_or_else(|| {
                SentinelError::InvalidPath("directory names must be valid UTF-8".to_owned())
            })?;
            if IGNORED_DIRECTORIES.contains(&name) {
                continue;
            }
            collect_files(root, &path, files)?;
        } else if metadata.is_file() {
            files.push(FileRecord {
                path: normalize_relative_path(root, &path)?,
                bytes: metadata.len(),
                sha256: hash_file(&path)?,
            });
        }
    }
    Ok(())
}

fn normalize_relative_path(root: &Path, path: &Path) -> Result<String> {
    let relative = path.strip_prefix(root).map_err(|_| {
        SentinelError::InvalidPath("entry was outside the selected root".to_owned())
    })?;
    let mut parts = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(value) => parts.push(value.to_str().ok_or_else(|| {
                SentinelError::InvalidPath("file names must be valid UTF-8".to_owned())
            })?),
            _ => {
                return Err(SentinelError::InvalidPath(
                    "path was not a normal relative file path".to_owned(),
                ))
            }
        }
    }
    if parts.is_empty() {
        return Err(SentinelError::InvalidPath("file path was empty".to_owned()));
    }
    Ok(parts.join("/"))
}

fn hash_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).map_err(|source| SentinelError::Io {
        action: "open artifact file",
        source,
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65_536];
    loop {
        let read = file.read(&mut buffer).map_err(|source| SentinelError::Io {
            action: "read artifact file",
            source,
        })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex_digest(hasher.finalize()))
}

fn validate_manifest(manifest: &Manifest) -> Result<()> {
    if manifest.format != FORMAT_VERSION || manifest.algorithm != ALGORITHM {
        return Err(SentinelError::Manifest(
            "only format 1 sha256 manifests are supported".to_owned(),
        ));
    }
    let mut paths = BTreeSet::new();
    for record in &manifest.files {
        if record.path.is_empty() || record.path.starts_with('/') || record.path.contains("../") {
            return Err(SentinelError::Manifest(
                "file paths must be normalized relative paths".to_owned(),
            ));
        }
        if record.sha256.len() != 64 || !record.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(SentinelError::Manifest(
                "sha256 values must be 64 hexadecimal characters".to_owned(),
            ));
        }
        if !paths.insert(record.path.as_str()) {
            return Err(SentinelError::Manifest(
                "file paths must be unique".to_owned(),
            ));
        }
    }
    Ok(())
}

pub fn write_manifest(path: &Path, manifest: &Manifest) -> Result<()> {
    validate_manifest(manifest)?;
    fs::write(path, manifest.to_json()).map_err(|source| SentinelError::Io {
        action: "write manifest",
        source,
    })
}

pub fn read_manifest(path: &Path) -> Result<Manifest> {
    let input = fs::read_to_string(path).map_err(|source| SentinelError::Io {
        action: "read manifest",
        source,
    })?;
    Manifest::from_json(&input)
}
