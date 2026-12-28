use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fmt;
use std::io::{Cursor, Read, Write};
use universo_metahub_contract::MetahubManifest;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const CONTAINER_SCHEMA_VERSION: u32 = 1;
pub const APPLICATION_DESCRIPTOR_SCHEMA_VERSION: u32 = 1;
pub const MAX_ARCHIVE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_ROOT_MANIFEST_BYTES: usize = 64 * 1024;
pub const MAX_METAHUB_BYTES: usize = 256 * 1024;
pub const EXPECTED_ARCHIVE_ENTRIES: usize = 2;
pub const METAHUB_CAPABILITY: &str = "metahub.contract.v1";
pub const APPLICATION_CAPABILITY: &str = "application.descriptor.v1";

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PackageManifest {
    pub container_schema_version: u32,
    pub package_id: String,
    pub package_revision: String,
    pub profile: PackageProfile,
    pub required_capabilities: Vec<String>,
    pub metahub: MetahubReference,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application: Option<ApplicationDescriptor>,
    pub entries: Vec<PayloadEntry>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub enum PackageProfile {
    #[serde(rename = "distribution")]
    Distribution,
    #[serde(rename = "metahub-only")]
    MetahubOnly,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MetahubReference {
    pub id: String,
    pub revision: String,
    pub entry_path: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationDescriptor {
    pub schema_version: u32,
    pub id: String,
    pub metahub_id: String,
    pub metahub_revision: String,
    pub labels: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PayloadEntry {
    pub path: String,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedPackage {
    pub manifest: PackageManifest,
    pub metahub: MetahubManifest,
    pub metahub_bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackageError {
    ArchiveTooLarge {
        bytes: usize,
        limit: usize,
    },
    InvalidArchive(String),
    InvalidManifest(String),
    UnsupportedContainerSchemaVersion(u32),
    UnsupportedCapability(String),
    DuplicateCapability(String),
    InvalidProfileCapabilities,
    InvalidIdentifier {
        field: String,
        value: String,
    },
    InvalidRevision(String),
    InvalidMetahubPath(String),
    InvalidEntryCount {
        count: usize,
    },
    InvalidEntrySize {
        path: String,
        size: u64,
        limit: usize,
    },
    InvalidDigest(String),
    MissingApplicationDescriptor,
    UnexpectedApplicationDescriptor,
    UnsupportedApplicationSchemaVersion(u32),
    InvalidApplicationDescriptor,
    InvalidApplicationLabels,
    UnsafeZipPath,
    UnexpectedZipEntry {
        expected: String,
        actual: String,
    },
    DirectoryEntry(String),
    SymlinkEntry(String),
    EncryptedEntry(String),
    EntryTooLarge {
        path: String,
        size: u64,
        limit: usize,
    },
    EntrySizeMismatch {
        path: String,
        declared: u64,
        actual: u64,
    },
    DigestMismatch(String),
    InvalidUtf8Metahub,
    InvalidMetahub(String),
    MetahubReferenceMismatch,
}

impl fmt::Display for PackageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ArchiveTooLarge { bytes, limit } => {
                write!(formatter, "archive is {bytes} bytes; maximum is {limit}")
            }
            Self::InvalidArchive(message) => write!(formatter, "invalid ZIP archive: {message}"),
            Self::InvalidManifest(message) => {
                write!(formatter, "invalid package manifest: {message}")
            }
            Self::UnsupportedContainerSchemaVersion(version) => {
                write!(formatter, "unsupported container schema version: {version}")
            }
            Self::UnsupportedCapability(capability) => {
                write!(formatter, "unsupported required capability `{capability}`")
            }
            Self::DuplicateCapability(capability) => {
                write!(formatter, "duplicate required capability `{capability}`")
            }
            Self::InvalidProfileCapabilities => {
                formatter.write_str("required capabilities do not match the package profile")
            }
            Self::InvalidIdentifier { field, value } => {
                write!(formatter, "invalid identifier in {field}: `{value}`")
            }
            Self::InvalidRevision(revision) => {
                write!(
                    formatter,
                    "invalid package or metahub revision `{revision}`"
                )
            }
            Self::InvalidMetahubPath(path) => {
                write!(formatter, "invalid canonical metahub path `{path}`")
            }
            Self::InvalidEntryCount { count } => {
                write!(
                    formatter,
                    "manifest declares {count} payload entries; expected one"
                )
            }
            Self::InvalidEntrySize { path, size, limit } => {
                write!(
                    formatter,
                    "payload `{path}` declares {size} bytes; maximum is {limit}"
                )
            }
            Self::InvalidDigest(path) => {
                write!(formatter, "payload `{path}` has an invalid SHA-256 value")
            }
            Self::MissingApplicationDescriptor => {
                formatter.write_str("distribution profile requires an application descriptor")
            }
            Self::UnexpectedApplicationDescriptor => {
                formatter.write_str("metahub-only profile cannot contain an application descriptor")
            }
            Self::UnsupportedApplicationSchemaVersion(version) => {
                write!(
                    formatter,
                    "unsupported application descriptor schema version: {version}"
                )
            }
            Self::InvalidApplicationDescriptor => formatter
                .write_str("application descriptor does not reference this metahub revision"),
            Self::InvalidApplicationLabels => {
                formatter.write_str("application descriptor labels are invalid")
            }
            Self::UnsafeZipPath => formatter.write_str("ZIP entry path is unsafe"),
            Self::UnexpectedZipEntry { expected, actual } => {
                write!(
                    formatter,
                    "expected ZIP entry `{expected}`, found `{actual}`"
                )
            }
            Self::DirectoryEntry(path) => {
                write!(formatter, "directory entry `{path}` is not allowed")
            }
            Self::SymlinkEntry(path) => {
                write!(formatter, "symlink entry `{path}` is not allowed")
            }
            Self::EncryptedEntry(path) => {
                write!(formatter, "encrypted entry `{path}` is not allowed")
            }
            Self::EntryTooLarge { path, size, limit } => {
                write!(
                    formatter,
                    "ZIP entry `{path}` is {size} bytes; maximum is {limit}"
                )
            }
            Self::EntrySizeMismatch {
                path,
                declared,
                actual,
            } => write!(
                formatter,
                "ZIP entry `{path}` has {actual} bytes, manifest declares {declared}"
            ),
            Self::DigestMismatch(path) => {
                write!(formatter, "SHA-256 mismatch for ZIP entry `{path}`")
            }
            Self::InvalidUtf8Metahub => formatter.write_str("metahub payload is not valid UTF-8"),
            Self::InvalidMetahub(message) => {
                write!(formatter, "invalid metahub payload: {message}")
            }
            Self::MetahubReferenceMismatch => formatter
                .write_str("metahub payload identity or revision does not match the package"),
        }
    }
}

impl std::error::Error for PackageError {}

pub fn create_package_archive(
    package_id: &str,
    package_revision: &str,
    profile: PackageProfile,
    metahub_bytes: &[u8],
    application: Option<ApplicationDescriptor>,
) -> Result<Vec<u8>, PackageError> {
    if metahub_bytes.is_empty() || metahub_bytes.len() > MAX_METAHUB_BYTES {
        return Err(PackageError::InvalidEntrySize {
            path: "metahub.json".to_owned(),
            size: metahub_bytes.len() as u64,
            limit: MAX_METAHUB_BYTES,
        });
    }
    let metahub_document =
        std::str::from_utf8(metahub_bytes).map_err(|_| PackageError::InvalidUtf8Metahub)?;
    let metahub = MetahubManifest::parse(metahub_document)
        .map_err(|error| PackageError::InvalidMetahub(error.to_string()))?;
    let entry_path = canonical_metahub_path(&metahub.metahub_id, &metahub.revision);
    let required_capabilities = match profile {
        PackageProfile::Distribution => {
            vec![
                METAHUB_CAPABILITY.to_owned(),
                APPLICATION_CAPABILITY.to_owned(),
            ]
        }
        PackageProfile::MetahubOnly => vec![METAHUB_CAPABILITY.to_owned()],
    };
    let manifest = PackageManifest {
        container_schema_version: CONTAINER_SCHEMA_VERSION,
        package_id: package_id.to_owned(),
        package_revision: package_revision.to_owned(),
        profile,
        required_capabilities,
        metahub: MetahubReference {
            id: metahub.metahub_id.clone(),
            revision: metahub.revision.clone(),
            entry_path: entry_path.clone(),
        },
        application,
        entries: vec![PayloadEntry {
            path: entry_path.clone(),
            size_bytes: metahub_bytes.len() as u64,
            sha256: sha256_hex(metahub_bytes),
        }],
    };
    validate_manifest(&manifest)?;
    validate_application_descriptor(&manifest, &metahub)?;
    let manifest_bytes = serde_json::to_vec(&manifest)
        .map_err(|error| PackageError::InvalidManifest(error.to_string()))?;
    if manifest_bytes.len() > MAX_ROOT_MANIFEST_BYTES {
        return Err(PackageError::EntryTooLarge {
            path: "manifest.json".to_owned(),
            size: manifest_bytes.len() as u64,
            limit: MAX_ROOT_MANIFEST_BYTES,
        });
    }

    let cursor = Cursor::new(Vec::new());
    let mut writer = ZipWriter::new(cursor);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    writer
        .start_file("manifest.json", options)
        .map_err(|error| PackageError::InvalidArchive(error.to_string()))?;
    writer
        .write_all(&manifest_bytes)
        .map_err(|error| PackageError::InvalidArchive(error.to_string()))?;
    writer
        .start_file(entry_path, options)
        .map_err(|error| PackageError::InvalidArchive(error.to_string()))?;
    writer
        .write_all(metahub_bytes)
        .map_err(|error| PackageError::InvalidArchive(error.to_string()))?;
    let archive = writer
        .finish()
        .map_err(|error| PackageError::InvalidArchive(error.to_string()))?
        .into_inner();
    if archive.len() > MAX_ARCHIVE_BYTES {
        return Err(PackageError::ArchiveTooLarge {
            bytes: archive.len(),
            limit: MAX_ARCHIVE_BYTES,
        });
    }
    validate_package_archive(&archive)?;
    Ok(archive)
}

pub fn validate_package_archive(bytes: &[u8]) -> Result<ValidatedPackage, PackageError> {
    if bytes.len() > MAX_ARCHIVE_BYTES {
        return Err(PackageError::ArchiveTooLarge {
            bytes: bytes.len(),
            limit: MAX_ARCHIVE_BYTES,
        });
    }

    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| PackageError::InvalidArchive(error.to_string()))?;
    if archive.len() != EXPECTED_ARCHIVE_ENTRIES {
        return Err(PackageError::InvalidArchive(format!(
            "expected {EXPECTED_ARCHIVE_ENTRIES} file entries, found {}",
            archive.len()
        )));
    }
    validate_zip_directory_count(bytes, archive.central_directory_start(), archive.len())?;

    let manifest_bytes = {
        let mut file = archive
            .by_index(0)
            .map_err(|error| PackageError::InvalidArchive(error.to_string()))?;
        validate_zip_file(&file, "manifest.json")?;
        let size = file.size();
        if size > MAX_ROOT_MANIFEST_BYTES as u64 {
            return Err(PackageError::EntryTooLarge {
                path: "manifest.json".to_owned(),
                size,
                limit: MAX_ROOT_MANIFEST_BYTES,
            });
        }
        read_zip_file_bounded(&mut file, "manifest.json", MAX_ROOT_MANIFEST_BYTES)?
    };

    let manifest: PackageManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|error| PackageError::InvalidManifest(error.to_string()))?;
    validate_manifest(&manifest)?;

    let entry = &manifest.entries[0];
    let metahub_bytes = {
        let mut file = archive
            .by_index(1)
            .map_err(|error| PackageError::InvalidArchive(error.to_string()))?;
        validate_zip_file(&file, &entry.path)?;
        let size = file.size();
        if size > MAX_METAHUB_BYTES as u64 {
            return Err(PackageError::EntryTooLarge {
                path: entry.path.clone(),
                size,
                limit: MAX_METAHUB_BYTES,
            });
        }
        if size != entry.size_bytes {
            return Err(PackageError::EntrySizeMismatch {
                path: entry.path.clone(),
                declared: entry.size_bytes,
                actual: size,
            });
        }
        read_zip_file_bounded(&mut file, &entry.path, MAX_METAHUB_BYTES)?
    };

    if sha256_hex(&metahub_bytes) != entry.sha256 {
        return Err(PackageError::DigestMismatch(entry.path.clone()));
    }

    let metahub_document =
        std::str::from_utf8(&metahub_bytes).map_err(|_| PackageError::InvalidUtf8Metahub)?;
    let metahub = MetahubManifest::parse(metahub_document)
        .map_err(|error| PackageError::InvalidMetahub(error.to_string()))?;
    if metahub.metahub_id != manifest.metahub.id || metahub.revision != manifest.metahub.revision {
        return Err(PackageError::MetahubReferenceMismatch);
    }

    validate_application_descriptor(&manifest, &metahub)?;

    Ok(ValidatedPackage {
        manifest,
        metahub,
        metahub_bytes,
    })
}

fn validate_zip_file<R: Read>(
    file: &zip::read::ZipFile<'_, R>,
    expected_path: &str,
) -> Result<(), PackageError> {
    if file.is_dir() {
        return Err(PackageError::DirectoryEntry(expected_path.to_owned()));
    }
    if file.is_symlink() {
        return Err(PackageError::SymlinkEntry(expected_path.to_owned()));
    }
    if file.encrypted() {
        return Err(PackageError::EncryptedEntry(expected_path.to_owned()));
    }
    file.enclosed_name().ok_or(PackageError::UnsafeZipPath)?;
    let actual_path = file.name();
    if actual_path != expected_path {
        return Err(PackageError::UnexpectedZipEntry {
            expected: expected_path.to_owned(),
            actual: actual_path.to_owned(),
        });
    }
    Ok(())
}

fn read_zip_file_bounded<R: Read>(
    file: &mut zip::read::ZipFile<'_, R>,
    path: &str,
    limit: usize,
) -> Result<Vec<u8>, PackageError> {
    let declared_size = file.size();
    if declared_size > limit as u64 {
        return Err(PackageError::EntryTooLarge {
            path: path.to_owned(),
            size: declared_size,
            limit,
        });
    }

    let mut content = Vec::with_capacity(declared_size as usize);
    file.take(limit as u64 + 1)
        .read_to_end(&mut content)
        .map_err(|error| PackageError::InvalidArchive(error.to_string()))?;
    if content.len() > limit {
        return Err(PackageError::EntryTooLarge {
            path: path.to_owned(),
            size: content.len() as u64,
            limit,
        });
    }
    if content.len() as u64 != declared_size {
        return Err(PackageError::EntrySizeMismatch {
            path: path.to_owned(),
            declared: declared_size,
            actual: content.len() as u64,
        });
    }
    Ok(content)
}

fn validate_manifest(manifest: &PackageManifest) -> Result<(), PackageError> {
    if manifest.container_schema_version != CONTAINER_SCHEMA_VERSION {
        return Err(PackageError::UnsupportedContainerSchemaVersion(
            manifest.container_schema_version,
        ));
    }
    validate_identifier("package_id", &manifest.package_id)?;
    validate_revision(&manifest.package_revision)?;
    validate_identifier("metahub.id", &manifest.metahub.id)?;
    validate_revision(&manifest.metahub.revision)?;

    let canonical_path = canonical_metahub_path(&manifest.metahub.id, &manifest.metahub.revision);
    if manifest.metahub.entry_path != canonical_path
        || !is_safe_relative_path(&manifest.metahub.entry_path)
    {
        return Err(PackageError::InvalidMetahubPath(
            manifest.metahub.entry_path.clone(),
        ));
    }

    if manifest.entries.len() != 1 {
        return Err(PackageError::InvalidEntryCount {
            count: manifest.entries.len(),
        });
    }
    let entry = &manifest.entries[0];
    if entry.path != manifest.metahub.entry_path || !is_safe_relative_path(&entry.path) {
        return Err(PackageError::InvalidMetahubPath(entry.path.clone()));
    }
    if entry.size_bytes == 0 || entry.size_bytes > MAX_METAHUB_BYTES as u64 {
        return Err(PackageError::InvalidEntrySize {
            path: entry.path.clone(),
            size: entry.size_bytes,
            limit: MAX_METAHUB_BYTES,
        });
    }
    if !is_lower_hex_digest(&entry.sha256) {
        return Err(PackageError::InvalidDigest(entry.path.clone()));
    }

    let mut capabilities: HashSet<&str> =
        HashSet::with_capacity(manifest.required_capabilities.len());
    for capability in &manifest.required_capabilities {
        if capability != METAHUB_CAPABILITY && capability != APPLICATION_CAPABILITY {
            return Err(PackageError::UnsupportedCapability(capability.clone()));
        }
        if !capabilities.insert(capability.as_str()) {
            return Err(PackageError::DuplicateCapability(capability.clone()));
        }
    }

    let has_metahub_capability = capabilities.contains(METAHUB_CAPABILITY);
    let has_application_capability = capabilities.contains(APPLICATION_CAPABILITY);
    let capabilities_match = match manifest.profile {
        PackageProfile::Distribution => has_metahub_capability && has_application_capability,
        PackageProfile::MetahubOnly => has_metahub_capability && !has_application_capability,
    };
    if !capabilities_match {
        return Err(PackageError::InvalidProfileCapabilities);
    }

    match (&manifest.profile, &manifest.application) {
        (PackageProfile::Distribution, None) => {
            return Err(PackageError::MissingApplicationDescriptor);
        }
        (PackageProfile::MetahubOnly, Some(_)) => {
            return Err(PackageError::UnexpectedApplicationDescriptor);
        }
        (PackageProfile::Distribution, Some(application)) => {
            if application.schema_version != APPLICATION_DESCRIPTOR_SCHEMA_VERSION {
                return Err(PackageError::UnsupportedApplicationSchemaVersion(
                    application.schema_version,
                ));
            }
            validate_identifier("application.id", &application.id)?;
            if application.metahub_id != manifest.metahub.id
                || application.metahub_revision != manifest.metahub.revision
            {
                return Err(PackageError::InvalidApplicationDescriptor);
            }
        }
        (PackageProfile::MetahubOnly, None) => {}
    }

    Ok(())
}

fn validate_application_descriptor(
    manifest: &PackageManifest,
    metahub: &MetahubManifest,
) -> Result<(), PackageError> {
    let Some(application) = &manifest.application else {
        return Ok(());
    };
    validate_application_labels(application, metahub)
}

pub fn validate_application_labels(
    application: &ApplicationDescriptor,
    metahub: &MetahubManifest,
) -> Result<(), PackageError> {
    if application.labels.is_empty()
        || application.labels.len() > universo_metahub_contract::MAX_LABELS_PER_OBJECT
        || !application.labels.contains_key(&metahub.default_locale)
    {
        return Err(PackageError::InvalidApplicationLabels);
    }
    for (locale, label) in &application.labels {
        if !is_valid_locale(locale)
            || label.trim().is_empty()
            || label.chars().count() > universo_metahub_contract::MAX_LABEL_CHARS
        {
            return Err(PackageError::InvalidApplicationLabels);
        }
    }
    Ok(())
}

/// Check the physical entries, since the zip reader indexes them by name.
pub fn validate_zip_directory_count(
    bytes: &[u8],
    offset: u64,
    expected: usize,
) -> Result<(), PackageError> {
    let invalid =
        || PackageError::InvalidArchive("unexpected ZIP central directory entries".to_owned());
    let mut directory = bytes
        .get(usize::try_from(offset).map_err(|_| invalid())?..)
        .ok_or_else(invalid)?;
    for _ in 0..expected {
        let header = directory.get(..46).ok_or_else(invalid)?;
        if !header.starts_with(b"PK\x01\x02") {
            return Err(invalid());
        }
        let trailing_bytes: usize = header[28..34]
            .chunks_exact(2)
            .map(|pair| usize::from(u16::from_le_bytes([pair[0], pair[1]])))
            .sum();
        directory = directory.get(46 + trailing_bytes..).ok_or_else(invalid)?;
    }
    if !directory.starts_with(b"PK\x05\x06") && !directory.starts_with(b"PK\x06\x06") {
        return Err(invalid());
    }
    Ok(())
}

fn validate_identifier(field: &str, value: &str) -> Result<(), PackageError> {
    let bytes = value.as_bytes();
    let valid = !bytes.is_empty()
        && bytes.len() <= universo_metahub_contract::MAX_ID_BYTES
        && bytes[0].is_ascii_lowercase()
        && bytes[1..].iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_' | b'.')
        });
    if valid {
        Ok(())
    } else {
        Err(PackageError::InvalidIdentifier {
            field: field.to_owned(),
            value: value.to_owned(),
        })
    }
}

fn validate_revision(revision: &str) -> Result<(), PackageError> {
    let valid = !revision.is_empty()
        && revision.len() <= universo_metahub_contract::MAX_REVISION_BYTES
        && revision
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b'+'));
    if valid {
        Ok(())
    } else {
        Err(PackageError::InvalidRevision(revision.to_owned()))
    }
}

fn is_valid_locale(locale: &str) -> bool {
    let mut subtags = locale.split('-');
    let primary = subtags.next().unwrap_or_default();
    (2..=8).contains(&primary.len())
        && primary.bytes().all(|byte| byte.is_ascii_alphabetic())
        && locale.len() <= universo_metahub_contract::MAX_LOCALE_BYTES
        && subtags.all(|subtag| {
            (1..=8).contains(&subtag.len())
                && subtag.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
}

fn is_safe_relative_path(path: &str) -> bool {
    if path.is_empty()
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains(':')
        || path
            .bytes()
            .any(|byte| byte == 0 || byte.is_ascii_control())
    {
        return false;
    }
    path.split('/')
        .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn is_lower_hex_digest(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn canonical_metahub_path(id: &str, revision: &str) -> String {
    format!("payload/metahubs/{id}/{revision}/metahub.json")
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    const METAHUB_DOCUMENT: &str = include_str!("../../../metahubs/collections-basic/metahub.json");
    const METAHUB_ID: &str = "org.universo.collections";
    const METAHUB_REVISION: &str = "1.0.0";
    const METAHUB_PATH: &str = "payload/metahubs/org.universo.collections/1.0.0/metahub.json";

    fn application_descriptor() -> ApplicationDescriptor {
        ApplicationDescriptor {
            schema_version: APPLICATION_DESCRIPTOR_SCHEMA_VERSION,
            id: "org.universo.collections.desktop".to_owned(),
            metahub_id: METAHUB_ID.to_owned(),
            metahub_revision: METAHUB_REVISION.to_owned(),
            labels: BTreeMap::from([
                ("en".to_owned(), "Collections".to_owned()),
                ("ru".to_owned(), "Коллекции".to_owned()),
            ]),
        }
    }

    #[test]
    fn creates_archives_for_both_delivery_profiles() {
        let application_archive = create_package_archive(
            "org.universo.collections.package",
            "1.0.0",
            PackageProfile::Distribution,
            METAHUB_DOCUMENT.as_bytes(),
            Some(application_descriptor()),
        )
        .unwrap();
        let metahub_archive = create_package_archive(
            "org.universo.collections.metahub",
            "1.0.0",
            PackageProfile::MetahubOnly,
            METAHUB_DOCUMENT.as_bytes(),
            None,
        )
        .unwrap();

        assert_eq!(
            validate_package_archive(&application_archive)
                .unwrap()
                .manifest
                .profile,
            PackageProfile::Distribution
        );
        assert_eq!(
            validate_package_archive(&metahub_archive)
                .unwrap()
                .manifest
                .profile,
            PackageProfile::MetahubOnly
        );
    }

    fn manifest(profile: PackageProfile) -> PackageManifest {
        let application = match profile {
            PackageProfile::Distribution => Some(application_descriptor()),
            PackageProfile::MetahubOnly => None,
        };
        let required_capabilities = match profile {
            PackageProfile::Distribution => vec![
                METAHUB_CAPABILITY.to_owned(),
                APPLICATION_CAPABILITY.to_owned(),
            ],
            PackageProfile::MetahubOnly => vec![METAHUB_CAPABILITY.to_owned()],
        };
        PackageManifest {
            container_schema_version: CONTAINER_SCHEMA_VERSION,
            package_id: "org.universo.collections.package".to_owned(),
            package_revision: "1.0.0".to_owned(),
            profile,
            required_capabilities,
            metahub: MetahubReference {
                id: METAHUB_ID.to_owned(),
                revision: METAHUB_REVISION.to_owned(),
                entry_path: METAHUB_PATH.to_owned(),
            },
            application,
            entries: vec![PayloadEntry {
                path: METAHUB_PATH.to_owned(),
                size_bytes: METAHUB_DOCUMENT.len() as u64,
                sha256: sha256_hex(METAHUB_DOCUMENT.as_bytes()),
            }],
        }
    }

    fn build_archive(
        manifest: &PackageManifest,
        payload_path: &str,
        payload: &[u8],
        extra_entry: Option<(&str, &[u8])>,
    ) -> Vec<u8> {
        let cursor = Cursor::new(Vec::new());
        let mut writer = ZipWriter::new(cursor);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        writer.start_file("manifest.json", options).unwrap();
        writer
            .write_all(&serde_json::to_vec(manifest).unwrap())
            .unwrap();
        writer.start_file(payload_path, options).unwrap();
        writer.write_all(payload).unwrap();
        if let Some((path, content)) = extra_entry {
            writer.start_file(path, options).unwrap();
            writer.write_all(content).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn build_archive_with_special_payload_entry(
        manifest: &PackageManifest,
        add_payload: impl FnOnce(&mut ZipWriter<Cursor<Vec<u8>>>, SimpleFileOptions),
    ) -> Vec<u8> {
        let cursor = Cursor::new(Vec::new());
        let mut writer = ZipWriter::new(cursor);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        writer.start_file("manifest.json", options).unwrap();
        writer
            .write_all(&serde_json::to_vec(manifest).unwrap())
            .unwrap();
        add_payload(&mut writer, options);
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn validates_distribution_profile_and_exact_metahub_reference() {
        let manifest = manifest(PackageProfile::Distribution);
        let archive = build_archive(&manifest, METAHUB_PATH, METAHUB_DOCUMENT.as_bytes(), None);

        let validated = validate_package_archive(&archive).unwrap();

        assert_eq!(validated.manifest.profile, PackageProfile::Distribution);
        assert_eq!(validated.metahub.metahub_id, METAHUB_ID);
        assert_eq!(validated.metahub.revision, METAHUB_REVISION);
        assert_eq!(
            validated.manifest.application.unwrap().metahub_revision,
            METAHUB_REVISION
        );
        assert_eq!(validated.metahub_bytes, METAHUB_DOCUMENT.as_bytes());
    }

    #[test]
    fn validates_metahub_only_profile_without_an_application() {
        let manifest = manifest(PackageProfile::MetahubOnly);
        let archive = build_archive(&manifest, METAHUB_PATH, METAHUB_DOCUMENT.as_bytes(), None);

        let validated = validate_package_archive(&archive).unwrap();

        assert_eq!(validated.manifest.profile, PackageProfile::MetahubOnly);
        assert!(validated.manifest.application.is_none());
    }

    #[test]
    fn rejects_a_distribution_without_an_application_descriptor() {
        let mut manifest = manifest(PackageProfile::Distribution);
        manifest.application = None;
        let archive = build_archive(&manifest, METAHUB_PATH, METAHUB_DOCUMENT.as_bytes(), None);

        assert_eq!(
            validate_package_archive(&archive).unwrap_err(),
            PackageError::MissingApplicationDescriptor
        );
    }

    #[test]
    fn rejects_an_application_descriptor_on_a_metahub_only_package() {
        let mut manifest = manifest(PackageProfile::MetahubOnly);
        manifest.application = Some(application_descriptor());
        let archive = build_archive(&manifest, METAHUB_PATH, METAHUB_DOCUMENT.as_bytes(), None);

        assert_eq!(
            validate_package_archive(&archive).unwrap_err(),
            PackageError::UnexpectedApplicationDescriptor
        );
    }

    #[test]
    fn rejects_unknown_required_capabilities() {
        let mut manifest = manifest(PackageProfile::MetahubOnly);
        manifest.required_capabilities.push("exec.v1".to_owned());
        let archive = build_archive(&manifest, METAHUB_PATH, METAHUB_DOCUMENT.as_bytes(), None);

        assert_eq!(
            validate_package_archive(&archive).unwrap_err(),
            PackageError::UnsupportedCapability("exec.v1".to_owned())
        );
    }

    #[test]
    fn rejects_application_descriptor_with_a_different_metahub_revision() {
        let mut manifest = manifest(PackageProfile::Distribution);
        manifest.application.as_mut().unwrap().metahub_revision = "2.0.0".to_owned();
        let archive = build_archive(&manifest, METAHUB_PATH, METAHUB_DOCUMENT.as_bytes(), None);

        assert_eq!(
            validate_package_archive(&archive).unwrap_err(),
            PackageError::InvalidApplicationDescriptor
        );
    }

    #[test]
    fn rejects_an_unsafe_zip_path() {
        let manifest = manifest(PackageProfile::MetahubOnly);
        let archive = build_archive(
            &manifest,
            "payload/../../escape.json",
            METAHUB_DOCUMENT.as_bytes(),
            None,
        );

        assert_eq!(
            validate_package_archive(&archive).unwrap_err(),
            PackageError::UnsafeZipPath
        );
    }

    #[test]
    fn rejects_a_noncanonical_zip_path() {
        let manifest = manifest(PackageProfile::MetahubOnly);
        let noncanonical_path = METAHUB_PATH.replace("/1.0.0/", "/./1.0.0/");
        let archive = build_archive(
            &manifest,
            &noncanonical_path,
            METAHUB_DOCUMENT.as_bytes(),
            None,
        );

        assert!(validate_package_archive(&archive).is_err());
    }

    #[test]
    fn rejects_a_metahub_payload_with_a_different_revision() {
        let mut manifest = manifest(PackageProfile::MetahubOnly);
        manifest.metahub.revision = "2.0.0".to_owned();
        manifest.metahub.entry_path =
            "payload/metahubs/org.universo.collections/2.0.0/metahub.json".to_owned();
        manifest.entries[0].path = manifest.metahub.entry_path.clone();
        let archive = build_archive(
            &manifest,
            &manifest.metahub.entry_path,
            METAHUB_DOCUMENT.as_bytes(),
            None,
        );

        assert_eq!(
            validate_package_archive(&archive).unwrap_err(),
            PackageError::MetahubReferenceMismatch
        );
    }

    #[test]
    fn rejects_extra_zip_entries() {
        let manifest = manifest(PackageProfile::MetahubOnly);
        let archive = build_archive(
            &manifest,
            METAHUB_PATH,
            METAHUB_DOCUMENT.as_bytes(),
            Some(("payload/extra.json", b"{}")),
        );

        assert!(matches!(
            validate_package_archive(&archive),
            Err(PackageError::InvalidArchive(_))
        ));
    }

    #[test]
    fn rejects_a_manifest_size_mismatch() {
        let mut manifest = manifest(PackageProfile::MetahubOnly);
        manifest.entries[0].size_bytes += 1;
        let archive = build_archive(&manifest, METAHUB_PATH, METAHUB_DOCUMENT.as_bytes(), None);

        assert!(matches!(
            validate_package_archive(&archive),
            Err(PackageError::EntrySizeMismatch { .. })
        ));
    }

    #[test]
    fn rejects_a_sha256_mismatch() {
        let mut manifest = manifest(PackageProfile::MetahubOnly);
        manifest.entries[0].sha256 = "0".repeat(64);
        let archive = build_archive(&manifest, METAHUB_PATH, METAHUB_DOCUMENT.as_bytes(), None);

        assert!(matches!(
            validate_package_archive(&archive),
            Err(PackageError::DigestMismatch(_))
        ));
    }

    #[test]
    fn rejects_zip_crc_corruption() {
        let manifest = manifest(PackageProfile::MetahubOnly);
        let mut archive = build_archive(&manifest, METAHUB_PATH, METAHUB_DOCUMENT.as_bytes(), None);
        let offset = archive
            .windows(METAHUB_DOCUMENT.len())
            .position(|window| window == METAHUB_DOCUMENT.as_bytes())
            .expect("stored payload is present in the archive");
        archive[offset] ^= 1;

        assert!(matches!(
            validate_package_archive(&archive),
            Err(PackageError::InvalidArchive(_))
        ));
    }

    #[test]
    fn rejects_directory_entries() {
        let manifest = manifest(PackageProfile::MetahubOnly);
        let archive = build_archive_with_special_payload_entry(&manifest, |writer, options| {
            writer
                .add_directory(format!("{METAHUB_PATH}/"), options)
                .unwrap();
        });

        assert!(matches!(
            validate_package_archive(&archive),
            Err(PackageError::DirectoryEntry(_))
        ));
    }

    #[test]
    fn rejects_symlink_entries() {
        let manifest = manifest(PackageProfile::MetahubOnly);
        let archive = build_archive_with_special_payload_entry(&manifest, |writer, options| {
            writer
                .add_symlink(METAHUB_PATH, "metahub.json", options)
                .unwrap();
        });

        assert!(matches!(
            validate_package_archive(&archive),
            Err(PackageError::SymlinkEntry(_))
        ));
    }

    #[test]
    fn rejects_a_root_manifest_over_its_byte_limit() {
        let mut manifest = manifest(PackageProfile::MetahubOnly);
        manifest.required_capabilities = vec![METAHUB_CAPABILITY.to_owned(); 4_000];
        let archive = build_archive(&manifest, METAHUB_PATH, METAHUB_DOCUMENT.as_bytes(), None);

        assert!(matches!(
            validate_package_archive(&archive),
            Err(PackageError::EntryTooLarge { .. })
        ));
    }

    #[test]
    fn rejects_a_payload_larger_than_its_limit() {
        let mut manifest = manifest(PackageProfile::MetahubOnly);
        let payload = format!(
            "{}{}",
            METAHUB_DOCUMENT,
            " ".repeat(MAX_METAHUB_BYTES + 1 - METAHUB_DOCUMENT.len())
        );
        manifest.entries[0].size_bytes = MAX_METAHUB_BYTES as u64;
        manifest.entries[0].sha256 = sha256_hex(payload.as_bytes());
        let archive = build_archive(&manifest, METAHUB_PATH, payload.as_bytes(), None);

        assert!(matches!(
            validate_package_archive(&archive),
            Err(PackageError::EntryTooLarge { .. })
        ));
    }

    #[test]
    fn rejects_archives_over_the_byte_limit_before_parsing() {
        let archive = vec![0; MAX_ARCHIVE_BYTES + 1];

        assert!(matches!(
            validate_package_archive(&archive),
            Err(PackageError::ArchiveTooLarge { .. })
        ));
    }

    #[test]
    fn rejects_application_labels_missing_the_metahub_default_locale() {
        let mut manifest = manifest(PackageProfile::Distribution);
        manifest.application.as_mut().unwrap().labels.remove("ru");
        let archive = build_archive(&manifest, METAHUB_PATH, METAHUB_DOCUMENT.as_bytes(), None);

        assert_eq!(
            validate_package_archive(&archive).unwrap_err(),
            PackageError::InvalidApplicationLabels
        );
    }
}
#[test]
fn central_directory_count_includes_every_physical_entry() {
    let mut header = [0; 46];
    header[..4].copy_from_slice(b"PK\x01\x02");
    header[28..30].copy_from_slice(&4_u16.to_le_bytes());
    let mut directory = Vec::new();
    for _ in 0..2 {
        directory.extend_from_slice(&header);
        directory.extend_from_slice(b"same");
    }
    directory.extend_from_slice(b"PK\x05\x06");
    assert!(validate_zip_directory_count(&directory, 0, 2).is_ok());
    assert!(validate_zip_directory_count(&directory, 0, 1).is_err());
}
