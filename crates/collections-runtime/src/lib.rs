use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{Cursor, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use universo_distribution_package::{
    validate_application_labels, validate_package_archive, validate_zip_directory_count,
    ApplicationDescriptor, PackageProfile, APPLICATION_DESCRIPTOR_SCHEMA_VERSION,
    MAX_METAHUB_BYTES,
};
use universo_metahub_contract::{Field, FieldType, MetahubManifest, Preset};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const USER_DATA_SCHEMA_VERSION: u32 = 1;
pub const INSTALL_STATE_SCHEMA_VERSION: u32 = 1;
pub const BACKUP_SCHEMA_VERSION: u32 = 2;
pub const COLLECTIONS_APPLICATION_ID: &str = "org.universo.collections.desktop";
pub const MAX_COLLECTION_NAME_CHARS: usize = 128;
pub const MAX_PHOTO_BYTES: usize = 25 * 1024 * 1024;
pub const MAX_BACKUP_ARCHIVE_BYTES: usize = 512 * 1024 * 1024;
pub const MAX_BACKUP_DATA_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_BACKUP_ENTRIES: usize = 1_003;
// Reserve space for the manifest and ZIP headers when writing stored entries.
const MAX_BACKUP_PAYLOAD_BYTES: u64 = (MAX_BACKUP_ARCHIVE_BYTES - 1024 * 1024) as u64;
const CATALOG_STATE_FILE: &str = "catalog-state.json";
const BACKUP_DATA_PATH: &str = "data/user-data.json";
const BACKUP_METAHUB_PATH: &str = "model/metahub.json";

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub preset_id: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PhotoRef {
    pub id: String,
    pub name: String,
    pub mime_type: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Specimen {
    pub id: String,
    pub collection_id: String,
    pub preset_id: String,
    pub values: BTreeMap<String, Value>,
    pub photos: Vec<PhotoRef>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UserData {
    pub schema_version: u32,
    pub collections: Vec<Collection>,
    pub specimens: Vec<Specimen>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstalledMetahub {
    pub id: String,
    pub revision: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstalledPackage {
    pub package_id: String,
    pub package_revision: String,
    pub archive_sha256: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InstallState {
    pub schema_version: u32,
    pub applications: Vec<ApplicationDescriptor>,
    pub metahubs: Vec<InstalledMetahub>,
    pub packages: Vec<InstalledPackage>,
    pub active_application_id: String,
    pub active_metahub_id: String,
    pub active_metahub_revision: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct CatalogSnapshot {
    pub install_state: InstallState,
    pub metahub: MetahubManifest,
    pub user_data: UserData,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallOutcome {
    Installed,
    MetahubRegistered,
    AlreadyInstalled,
}

#[derive(Debug)]
pub enum RuntimeError {
    Io(std::io::Error),
    InvalidJson(String),
    InvalidMetahub(String),
    InvalidPackage(String),
    InvalidBackup(String),
    InvalidInput(String),
    NotFound(String),
    Conflict(String),
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "storage operation failed: {error}"),
            Self::InvalidJson(message) => write!(formatter, "stored data is invalid: {message}"),
            Self::InvalidMetahub(message) => write!(formatter, "metahub is invalid: {message}"),
            Self::InvalidPackage(message) => write!(formatter, "package was rejected: {message}"),
            Self::InvalidBackup(message) => write!(formatter, "backup was rejected: {message}"),
            Self::InvalidInput(message) => write!(formatter, "invalid input: {message}"),
            Self::NotFound(message) => write!(formatter, "not found: {message}"),
            Self::Conflict(message) => write!(formatter, "conflict: {message}"),
        }
    }
}

impl std::error::Error for RuntimeError {}

impl From<std::io::Error> for RuntimeError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

pub struct CatalogStore {
    root: PathBuf,
    _profile_lock: File,
    install_state: InstallState,
    metahub: MetahubManifest,
    user_data: UserData,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StoredCatalog<I = InstallState, D = UserData> {
    install_state: I,
    user_data: D,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct BackupManifest {
    backup_schema_version: u32,
    application: ApplicationDescriptor,
    entries: Vec<BackupEntry>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct BackupEntry {
    path: String,
    size_bytes: u64,
    sha256: String,
}

impl CatalogStore {
    pub fn open(
        root: impl Into<PathBuf>,
        initial_metahub_json: &str,
        initial_application: ApplicationDescriptor,
    ) -> Result<Self, RuntimeError> {
        let root = root.into();
        create_storage_directory(&root)?;
        let profile_lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("catalog.lock"))?;
        match profile_lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(RuntimeError::Conflict(
                    "Каталог уже открыт в другом экземпляре приложения".to_owned(),
                ));
            }
            Err(std::fs::TryLockError::Error(error)) => return Err(error.into()),
        }
        let state_path = root.join(CATALOG_STATE_FILE);
        recover_atomic_file(&state_path)?;

        let initial_metahub = MetahubManifest::parse(initial_metahub_json)
            .map_err(|error| RuntimeError::InvalidMetahub(error.to_string()))?;
        if initial_application.id != COLLECTIONS_APPLICATION_ID
            || initial_application.metahub_id != initial_metahub.metahub_id
            || initial_application.metahub_revision != initial_metahub.revision
        {
            return Err(RuntimeError::InvalidInput(
                "initial application descriptor must reference the built-in Collections metahub"
                    .to_owned(),
            ));
        }

        let (install_state, metahub, user_data) = if state_path.exists() {
            let bytes = fs::read(&state_path)?;
            let StoredCatalog {
                install_state: state,
                user_data,
            }: StoredCatalog = serde_json::from_slice(&bytes)
                .map_err(|error| RuntimeError::InvalidJson(error.to_string()))?;
            validate_install_state(&state)?;
            let metahub_path = installed_metahub_path(
                &root,
                &state.active_metahub_id,
                &state.active_metahub_revision,
            );
            let document = fs::read_to_string(metahub_path)?;
            let metahub = MetahubManifest::parse(&document)
                .map_err(|error| RuntimeError::InvalidMetahub(error.to_string()))?;
            if metahub.metahub_id != state.active_metahub_id
                || metahub.revision != state.active_metahub_revision
            {
                return Err(RuntimeError::InvalidJson(
                    "active metahub file does not match install state".to_owned(),
                ));
            }
            let installed_metahub = state
                .metahubs
                .iter()
                .find(|installed| {
                    installed.id == state.active_metahub_id
                        && installed.revision == state.active_metahub_revision
                })
                .ok_or_else(|| {
                    RuntimeError::InvalidJson("active metahub is not registered".to_owned())
                })?;
            if sha256_hex(document.as_bytes()) != installed_metahub.sha256 {
                return Err(RuntimeError::InvalidJson(
                    "active metahub content does not match its registered digest".to_owned(),
                ));
            }
            let active_application = state
                .applications
                .iter()
                .find(|app| app.id == state.active_application_id)
                .ok_or_else(|| {
                    RuntimeError::InvalidJson("active application is not registered".to_owned())
                })?;
            if active_application.metahub_id != state.active_metahub_id
                || active_application.metahub_revision != state.active_metahub_revision
            {
                return Err(RuntimeError::InvalidJson(
                    "active application references a different metahub revision".to_owned(),
                ));
            }
            validate_user_data(&user_data, &metahub, &root)?;
            (state, metahub, user_data)
        } else {
            let initial_state = initial_install_state(
                &root,
                initial_metahub_json.as_bytes(),
                &initial_metahub,
                initial_application,
            )?;
            let user_data = empty_user_data();
            persist_catalog(&root, &initial_state, &user_data)?;
            (initial_state, initial_metahub, user_data)
        };

        Ok(Self {
            root,
            _profile_lock: profile_lock,
            install_state,
            metahub,
            user_data,
        })
    }

    pub fn snapshot(&self) -> CatalogSnapshot {
        CatalogSnapshot {
            install_state: self.install_state.clone(),
            metahub: self.metahub.clone(),
            user_data: self.user_data.clone(),
        }
    }

    pub fn search_specimens(
        &self,
        query: &str,
        collection_id: Option<&str>,
        preset_id: Option<&str>,
    ) -> Vec<Specimen> {
        let query = normalize_search_text(query.trim());
        self.user_data
            .specimens
            .iter()
            .filter(|specimen| {
                if collection_id.is_some_and(|id| specimen.collection_id != id)
                    || preset_id.is_some_and(|id| specimen.preset_id != id)
                {
                    return false;
                }
                if query.is_empty() {
                    return true;
                }
                let Some(preset) = self
                    .metahub
                    .presets
                    .iter()
                    .find(|preset| preset.id == specimen.preset_id)
                else {
                    return false;
                };
                let searchable = preset
                    .fields
                    .iter()
                    .filter(|field| field.searchable)
                    .filter_map(|field| specimen.values.get(&field.id))
                    .map(|value| {
                        value
                            .as_str()
                            .map_or_else(|| value.to_string(), ToOwned::to_owned)
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                normalize_search_text(&searchable).contains(&query)
            })
            .cloned()
            .collect()
    }

    pub fn add_collection(
        &mut self,
        name: &str,
        preset_id: &str,
    ) -> Result<Collection, RuntimeError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_COLLECTION_NAME_CHARS {
            return Err(RuntimeError::InvalidInput(format!(
                "collection name must contain 1–{MAX_COLLECTION_NAME_CHARS} characters"
            )));
        }
        preset(&self.metahub, preset_id)?;

        let collection = Collection {
            id: new_id("collection"),
            name: name.to_owned(),
            preset_id: preset_id.to_owned(),
        };
        let mut next = self.user_data.clone();
        next.collections.push(collection.clone());
        self.commit_user_data(next)?;
        Ok(collection)
    }

    pub fn rename_collection(
        &mut self,
        collection_id: &str,
        name: &str,
    ) -> Result<Collection, RuntimeError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_COLLECTION_NAME_CHARS {
            return Err(RuntimeError::InvalidInput(format!(
                "collection name must contain 1–{MAX_COLLECTION_NAME_CHARS} characters"
            )));
        }
        let mut next = self.user_data.clone();
        let collection = next
            .collections
            .iter_mut()
            .find(|collection| collection.id == collection_id)
            .ok_or_else(|| RuntimeError::NotFound(format!("collection `{collection_id}`")))?;
        collection.name = name.to_owned();
        let updated = collection.clone();
        self.commit_user_data(next)?;
        Ok(updated)
    }

    pub fn delete_collection(&mut self, collection_id: &str) -> Result<(), RuntimeError> {
        if self
            .user_data
            .specimens
            .iter()
            .any(|specimen| specimen.collection_id == collection_id)
        {
            return Err(RuntimeError::Conflict(
                "collection still contains physical specimens".to_owned(),
            ));
        }
        let mut next = self.user_data.clone();
        let original_len = next.collections.len();
        next.collections
            .retain(|collection| collection.id != collection_id);
        if next.collections.len() == original_len {
            return Err(RuntimeError::NotFound(format!(
                "collection `{collection_id}`"
            )));
        }
        self.commit_user_data(next)
    }

    pub fn save_specimen(
        &mut self,
        specimen_id: Option<&str>,
        collection_id: &str,
        values: BTreeMap<String, Value>,
        photos: Vec<PhotoRef>,
    ) -> Result<Specimen, RuntimeError> {
        let collection = self
            .user_data
            .collections
            .iter()
            .find(|collection| collection.id == collection_id)
            .ok_or_else(|| RuntimeError::NotFound(format!("collection `{collection_id}`")))?;
        let collection = collection.clone();
        let preset = preset(&self.metahub, &collection.preset_id)?;
        validate_specimen_values(preset, &values, &photos)?;
        validate_photo_refs(&photos)?;

        let id = match specimen_id {
            Some(id) => {
                if !self.user_data.specimens.iter().any(|item| item.id == id) {
                    return Err(RuntimeError::NotFound(format!("specimen `{id}`")));
                }
                id.to_owned()
            }
            None => new_id("specimen"),
        };
        let specimen = Specimen {
            id: id.clone(),
            collection_id: collection.id,
            preset_id: collection.preset_id,
            values,
            photos,
        };

        let mut next = self.user_data.clone();
        if let Some(position) = next.specimens.iter().position(|item| item.id == id) {
            next.specimens[position] = specimen.clone();
        } else {
            next.specimens.push(specimen.clone());
        }
        self.commit_user_data(next)?;
        Ok(specimen)
    }

    pub fn delete_specimen(&mut self, specimen_id: &str) -> Result<(), RuntimeError> {
        let mut next = self.user_data.clone();
        let original_len = next.specimens.len();
        next.specimens.retain(|specimen| specimen.id != specimen_id);
        if next.specimens.len() == original_len {
            return Err(RuntimeError::NotFound(format!("specimen `{specimen_id}`")));
        }
        self.commit_user_data(next)
    }

    pub fn store_photo(
        &self,
        name: &str,
        mime_type: &str,
        bytes: &[u8],
    ) -> Result<PhotoRef, RuntimeError> {
        if bytes.is_empty() || bytes.len() > MAX_PHOTO_BYTES {
            return Err(RuntimeError::InvalidInput(format!(
                "photo size must be between 1 and {MAX_PHOTO_BYTES} bytes"
            )));
        }
        if !matches!(
            mime_type,
            "image/jpeg" | "image/png" | "image/webp" | "image/gif"
        ) {
            return Err(RuntimeError::InvalidInput(
                "photo type must be JPEG, PNG, WebP, or GIF".to_owned(),
            ));
        }
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 255 {
            return Err(RuntimeError::InvalidInput(
                "photo file name must contain 1–255 characters".to_owned(),
            ));
        }

        let id = sha256_hex(bytes);
        let path = media_path(&self.root, &id)?;
        if path.exists() {
            let existing = fs::read(&path)?;
            if sha256_hex(&existing) != id {
                return Err(RuntimeError::Conflict(
                    "existing media content does not match its content ID".to_owned(),
                ));
            }
        } else {
            write_new_file(&path, bytes)?;
        }
        Ok(PhotoRef {
            id,
            name: name.to_owned(),
            mime_type: mime_type.to_owned(),
        })
    }

    pub fn read_photo(&self, photo_id: &str) -> Result<Vec<u8>, RuntimeError> {
        let path = media_path(&self.root, photo_id)?;
        let bytes = fs::read(path)?;
        if sha256_hex(&bytes) != photo_id {
            return Err(RuntimeError::InvalidJson(
                "stored photo does not match its content ID".to_owned(),
            ));
        }
        Ok(bytes)
    }

    pub fn install_package(
        &mut self,
        archive_bytes: &[u8],
    ) -> Result<InstallOutcome, RuntimeError> {
        let package = validate_package_archive(archive_bytes)
            .map_err(|error| RuntimeError::InvalidPackage(error.to_string()))?;
        let archive_sha256 = sha256_hex(archive_bytes);

        if let Some(installed) = self.install_state.packages.iter().find(|installed| {
            installed.package_id == package.manifest.package_id
                && installed.package_revision == package.manifest.package_revision
        }) {
            if installed.archive_sha256 == archive_sha256 {
                return Ok(InstallOutcome::AlreadyInstalled);
            }
            return Err(RuntimeError::Conflict(
                "package identity and revision already exist with different contents".to_owned(),
            ));
        }

        let metahub_sha256 = sha256_hex(&package.metahub_bytes);
        if let Some(installed) = self.install_state.metahubs.iter().find(|installed| {
            installed.id == package.metahub.metahub_id
                && installed.revision == package.metahub.revision
        }) {
            if installed.sha256 != metahub_sha256 {
                return Err(RuntimeError::Conflict(
                    "metahub identity and revision already exist with different contents"
                        .to_owned(),
                ));
            }
        }

        let is_distribution = package.manifest.profile == PackageProfile::Distribution;
        if is_distribution {
            let application = package.manifest.application.as_ref().ok_or_else(|| {
                RuntimeError::InvalidPackage(
                    "distribution package has no application descriptor".to_owned(),
                )
            })?;
            if application.id != self.install_state.active_application_id {
                return Err(RuntimeError::InvalidPackage(
                    "this runtime only supports the installed Collections application".to_owned(),
                ));
            }
            validate_compatible_update(&self.metahub, &package.metahub, &self.user_data)?;
        }

        write_immutable_metahub(&self.root, &package.metahub, &package.metahub_bytes)?;
        let mut next = self.install_state.clone();
        if !next.metahubs.iter().any(|item| {
            item.id == package.metahub.metahub_id && item.revision == package.metahub.revision
        }) {
            next.metahubs.push(InstalledMetahub {
                id: package.metahub.metahub_id.clone(),
                revision: package.metahub.revision.clone(),
                sha256: metahub_sha256,
            });
        }
        next.packages.push(InstalledPackage {
            package_id: package.manifest.package_id.clone(),
            package_revision: package.manifest.package_revision.clone(),
            archive_sha256,
        });

        if is_distribution {
            let application = package.manifest.application.clone().ok_or_else(|| {
                RuntimeError::InvalidPackage("application descriptor disappeared".to_owned())
            })?;
            if let Some(existing) = next
                .applications
                .iter_mut()
                .find(|existing| existing.id == application.id)
            {
                *existing = application.clone();
            } else {
                next.applications.push(application.clone());
            }
            next.active_application_id = application.id;
            next.active_metahub_id = package.metahub.metahub_id.clone();
            next.active_metahub_revision = package.metahub.revision.clone();
        }
        validate_install_state(&next)?;
        persist_catalog(&self.root, &next, &self.user_data)?;

        self.install_state = next;
        if is_distribution {
            self.metahub = package.metahub;
        }

        Ok(if is_distribution {
            InstallOutcome::Installed
        } else {
            InstallOutcome::MetahubRegistered
        })
    }

    pub fn create_backup(&self) -> Result<Vec<u8>, RuntimeError> {
        let entries = backup_entries(&self.root, &self.install_state, &self.user_data)?;
        let application = self
            .install_state
            .applications
            .iter()
            .find(|app| app.id == self.install_state.active_application_id)
            .expect("validated active application")
            .clone();
        let manifest = BackupManifest {
            backup_schema_version: BACKUP_SCHEMA_VERSION,
            application,
            entries,
        };
        let manifest_bytes = serde_json::to_vec(&manifest)
            .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
        let cursor = Cursor::new(Vec::new());
        let mut writer = ZipWriter::new(cursor);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        write_zip_entry(&mut writer, "manifest.json", &manifest_bytes, options)?;
        for entry in &manifest.entries {
            let bytes = match entry.path.as_str() {
                BACKUP_DATA_PATH => serde_json::to_vec(&self.user_data)
                    .map_err(|error| RuntimeError::InvalidJson(error.to_string()))?,
                BACKUP_METAHUB_PATH => fs::read(installed_metahub_path(
                    &self.root,
                    &self.metahub.metahub_id,
                    &self.metahub.revision,
                ))?,
                path => fs::read(media_path(
                    &self.root,
                    path.strip_prefix("media/").expect("media entry"),
                )?)?,
            };
            if bytes.len() as u64 != entry.size_bytes || sha256_hex(&bytes) != entry.sha256 {
                return Err(RuntimeError::InvalidBackup(format!(
                    "entry `{}` changed or is corrupted",
                    entry.path
                )));
            }
            write_zip_entry(&mut writer, &entry.path, &bytes, options)?;
        }
        let archive = writer
            .finish()
            .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?
            .into_inner();
        if archive.len() > MAX_BACKUP_ARCHIVE_BYTES {
            return Err(RuntimeError::InvalidBackup(format!(
                "backup archive exceeds the {MAX_BACKUP_ARCHIVE_BYTES}-byte limit"
            )));
        }
        Ok(archive)
    }

    pub fn restore_backup(
        &mut self,
        archive_bytes: &[u8],
    ) -> Result<CatalogSnapshot, RuntimeError> {
        let restored = validate_backup_archive(archive_bytes)?;
        let mut next = self.install_state.clone();
        let model = InstalledMetahub {
            id: restored.metahub.metahub_id.clone(),
            revision: restored.metahub.revision.clone(),
            sha256: sha256_hex(&restored.metahub_bytes),
        };
        if let Some(registered) = next
            .metahubs
            .iter()
            .find(|item| item.id == model.id && item.revision == model.revision)
        {
            if registered.sha256 != model.sha256 {
                return Err(RuntimeError::Conflict(
                    "backup metahub differs from the registered immutable revision".to_owned(),
                ));
            }
        } else {
            next.metahubs.push(model);
        }
        let application = next
            .applications
            .iter_mut()
            .find(|app| app.id == restored.application.id)
            .expect("validated Collections application");
        *application = restored.application;
        next.active_metahub_id = restored.metahub.metahub_id.clone();
        next.active_metahub_revision = restored.metahub.revision.clone();
        validate_install_state(&next)?;
        write_immutable_metahub(&self.root, &restored.metahub, &restored.metahub_bytes)?;
        for (id, bytes) in restored.media {
            let path = media_path(&self.root, &id)?;
            if path.exists() {
                let existing = fs::read(&path)?;
                if sha256_hex(&existing) != id {
                    return Err(RuntimeError::Conflict(
                        "existing media content does not match its content ID".to_owned(),
                    ));
                }
            } else {
                write_new_file(&path, &bytes)?;
            }
        }
        backup_entries(&self.root, &next, &restored.user_data)?;
        persist_catalog(&self.root, &next, &restored.user_data)?;
        self.install_state = next;
        self.metahub = restored.metahub;
        self.user_data = restored.user_data;
        Ok(self.snapshot())
    }

    fn commit_user_data(&mut self, next: UserData) -> Result<(), RuntimeError> {
        backup_entries(&self.root, &self.install_state, &next)?;
        validate_user_data(&next, &self.metahub, &self.root)?;
        persist_catalog(&self.root, &self.install_state, &next)?;
        self.user_data = next;
        Ok(())
    }
}

fn backup_entries(
    root: &Path,
    state: &InstallState,
    data: &UserData,
) -> Result<Vec<BackupEntry>, RuntimeError> {
    let data_bytes =
        serde_json::to_vec(data).map_err(|error| RuntimeError::InvalidJson(error.to_string()))?;
    let ids = referenced_photo_ids(data);
    if data_bytes.len() > MAX_BACKUP_DATA_BYTES || ids.len() + 3 > MAX_BACKUP_ENTRIES {
        return Err(RuntimeError::InvalidInput(
            "Достигнут лимит данных или фотографий резервной копии".to_owned(),
        ));
    }
    let model = state
        .metahubs
        .iter()
        .find(|model| {
            model.id == state.active_metahub_id && model.revision == state.active_metahub_revision
        })
        .expect("validated active metahub");
    let model_size = fs::metadata(installed_metahub_path(root, &model.id, &model.revision))?.len();
    if model_size == 0 || model_size > MAX_METAHUB_BYTES as u64 {
        return Err(RuntimeError::InvalidJson(
            "installed metahub exceeds its size limit".to_owned(),
        ));
    }
    let mut total = (data_bytes.len() + MAX_METAHUB_BYTES) as u64;
    let mut entries = vec![
        BackupEntry {
            path: BACKUP_DATA_PATH.to_owned(),
            size_bytes: data_bytes.len() as u64,
            sha256: sha256_hex(&data_bytes),
        },
        BackupEntry {
            path: BACKUP_METAHUB_PATH.to_owned(),
            size_bytes: model_size,
            sha256: model.sha256.clone(),
        },
    ];
    for id in ids {
        let size = fs::metadata(media_path(root, &id)?)?.len();
        if size == 0 || size > MAX_PHOTO_BYTES as u64 {
            return Err(RuntimeError::InvalidInput(format!(
                "photo `{id}` has an invalid size"
            )));
        }
        total += size;
        if total > MAX_BACKUP_PAYLOAD_BYTES {
            return Err(RuntimeError::InvalidInput(
                "Достигнут лимит размера резервной копии".to_owned(),
            ));
        }
        entries.push(BackupEntry {
            path: format!("media/{id}"),
            size_bytes: size,
            sha256: id,
        });
    }
    Ok(entries)
}

fn persist_catalog(
    root: &Path,
    install_state: &InstallState,
    user_data: &UserData,
) -> Result<(), RuntimeError> {
    persist_json_atomic(
        &root.join(CATALOG_STATE_FILE),
        &StoredCatalog {
            install_state,
            user_data,
        },
    )
}

struct RestoredBackup {
    application: ApplicationDescriptor,
    metahub: MetahubManifest,
    metahub_bytes: Vec<u8>,
    user_data: UserData,
    media: BTreeMap<String, Vec<u8>>,
}

fn initial_install_state(
    root: &Path,
    metahub_bytes: &[u8],
    metahub: &MetahubManifest,
    application: ApplicationDescriptor,
) -> Result<InstallState, RuntimeError> {
    let metahub_sha256 = sha256_hex(metahub_bytes);
    let metahub_path = installed_metahub_path(root, &metahub.metahub_id, &metahub.revision);
    if metahub_path.exists() {
        let existing = fs::read(&metahub_path)?;
        if sha256_hex(&existing) != metahub_sha256 {
            return Err(RuntimeError::Conflict(
                "built-in metahub revision already exists with different contents".to_owned(),
            ));
        }
    } else {
        write_new_file(&metahub_path, metahub_bytes)?;
    }
    let state = InstallState {
        schema_version: INSTALL_STATE_SCHEMA_VERSION,
        applications: vec![application.clone()],
        metahubs: vec![InstalledMetahub {
            id: metahub.metahub_id.clone(),
            revision: metahub.revision.clone(),
            sha256: metahub_sha256,
        }],
        packages: Vec::new(),
        active_application_id: application.id,
        active_metahub_id: metahub.metahub_id.clone(),
        active_metahub_revision: metahub.revision.clone(),
    };
    validate_install_state(&state)?;
    Ok(state)
}

fn empty_user_data() -> UserData {
    UserData {
        schema_version: USER_DATA_SCHEMA_VERSION,
        collections: Vec::new(),
        specimens: Vec::new(),
    }
}

fn validate_install_state(state: &InstallState) -> Result<(), RuntimeError> {
    if state.schema_version != INSTALL_STATE_SCHEMA_VERSION {
        return Err(RuntimeError::InvalidJson(format!(
            "unsupported install-state schema version {}",
            state.schema_version
        )));
    }
    if !state
        .applications
        .iter()
        .any(|application| application.id == state.active_application_id)
    {
        return Err(RuntimeError::InvalidJson(
            "active application is not registered".to_owned(),
        ));
    }
    if !state.metahubs.iter().any(|metahub| {
        metahub.id == state.active_metahub_id && metahub.revision == state.active_metahub_revision
    }) {
        return Err(RuntimeError::InvalidJson(
            "active metahub revision is not registered".to_owned(),
        ));
    }
    let active_application = state
        .applications
        .iter()
        .find(|application| application.id == state.active_application_id)
        .expect("active application existence was checked above");
    if active_application.metahub_id != state.active_metahub_id
        || active_application.metahub_revision != state.active_metahub_revision
    {
        return Err(RuntimeError::InvalidJson(
            "active application references a different metahub revision".to_owned(),
        ));
    }
    for application in &state.applications {
        if !state.metahubs.iter().any(|metahub| {
            metahub.id == application.metahub_id && metahub.revision == application.metahub_revision
        }) {
            return Err(RuntimeError::InvalidJson(format!(
                "application `{}` references a missing metahub revision",
                application.id
            )));
        }
    }
    Ok(())
}

fn validate_user_data(
    data: &UserData,
    metahub: &MetahubManifest,
    root: &Path,
) -> Result<(), RuntimeError> {
    validate_user_data_without_files(data, metahub)?;
    for id in referenced_photo_ids(data) {
        let bytes = fs::read(media_path(root, &id)?)?;
        if sha256_hex(&bytes) != id {
            return Err(RuntimeError::InvalidJson(format!(
                "photo `{id}` is corrupted"
            )));
        }
    }
    Ok(())
}

fn validate_specimen_values(
    preset: &Preset,
    values: &BTreeMap<String, Value>,
    photos: &[PhotoRef],
) -> Result<(), RuntimeError> {
    for key in values.keys() {
        let field = preset
            .fields
            .iter()
            .find(|field| field.id == *key)
            .ok_or_else(|| {
                RuntimeError::InvalidInput(format!(
                    "field `{key}` is not declared by preset `{}`",
                    preset.id
                ))
            })?;
        if field.field_type == FieldType::Images {
            return Err(RuntimeError::InvalidInput(
                "image values must be stored as managed photo references".to_owned(),
            ));
        }
    }
    for field in &preset.fields {
        if field.field_type == FieldType::Images {
            if field.required && photos.is_empty() {
                return Err(RuntimeError::InvalidInput(format!(
                    "field `{}` requires at least one photo",
                    field.id
                )));
            }
            continue;
        }
        let value = values.get(&field.id);
        if field.required && value.is_none_or(Value::is_null) {
            return Err(RuntimeError::InvalidInput(format!(
                "field `{}` is required",
                field.id
            )));
        }
        if let Some(value) = value {
            if !value_matches_field(value, field) {
                return Err(RuntimeError::InvalidInput(format!(
                    "value for field `{}` has the wrong type",
                    field.id
                )));
            }
            if field.required && value.as_str().is_some_and(|text| text.trim().is_empty()) {
                return Err(RuntimeError::InvalidInput(format!(
                    "field `{}` is required",
                    field.id
                )));
            }
            if matches!(field.field_type, FieldType::Text | FieldType::Multiline)
                && value
                    .as_str()
                    .is_some_and(|text| text.chars().count() > 16_384)
            {
                return Err(RuntimeError::InvalidInput(format!(
                    "field `{}` is too long",
                    field.id
                )));
            }
            if field.id == "name"
                && value
                    .as_str()
                    .is_none_or(|text| text.trim().is_empty() || text.chars().count() > 256)
            {
                return Err(RuntimeError::InvalidInput(
                    "specimen name must contain 1–256 characters".to_owned(),
                ));
            }
            if field.field_type == FieldType::Date
                && value.as_str().is_some_and(|date| !is_valid_date(date))
            {
                return Err(RuntimeError::InvalidInput(format!(
                    "field `{}` must use YYYY-MM-DD",
                    field.id
                )));
            }
            if field.id == "year"
                && field.field_type == FieldType::Integer
                && !value
                    .as_i64()
                    .or_else(|| value.as_u64().and_then(|year| i64::try_from(year).ok()))
                    .is_some_and(|year| (1..=2099).contains(&year))
            {
                return Err(RuntimeError::InvalidInput(
                    "year must be between 1 and 2099".to_owned(),
                ));
            }
        }
    }
    Ok(())
}

fn value_matches_field(value: &Value, field: &Field) -> bool {
    match field.field_type {
        FieldType::Text | FieldType::Multiline => value.is_string(),
        FieldType::Integer => value.as_i64().is_some() || value.as_u64().is_some(),
        FieldType::Decimal => value.is_number(),
        FieldType::Date => value.as_str().is_some_and(|date| !date.trim().is_empty()),
        FieldType::Boolean => value.is_boolean(),
        FieldType::Images => false,
    }
}

fn is_valid_date(value: &str) -> bool {
    let date = value;
    let mut parts = date.split('-');
    let (Some(year), Some(month), Some(day), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let (Ok(year), Ok(month), Ok(day)) = (
        year.parse::<u32>(),
        month.parse::<u32>(),
        day.parse::<u32>(),
    ) else {
        return false;
    };
    if year == 0 || !(1..=12).contains(&month) {
        return false;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    date.len() == 10
        && date.as_bytes().get(4) == Some(&b'-')
        && date.as_bytes().get(7) == Some(&b'-')
        && (1..=days).contains(&day)
}

fn validate_photo_refs(photos: &[PhotoRef]) -> Result<(), RuntimeError> {
    let mut ids = BTreeSet::new();
    for photo in photos {
        if !is_lower_hex_digest(&photo.id)
            || !ids.insert(photo.id.as_str())
            || photo.name.trim().is_empty()
            || photo.name.chars().count() > 255
            || !matches!(
                photo.mime_type.as_str(),
                "image/jpeg" | "image/png" | "image/webp" | "image/gif"
            )
        {
            return Err(RuntimeError::InvalidInput(
                "photo reference is invalid or duplicated".to_owned(),
            ));
        }
    }
    Ok(())
}

fn validate_compatible_update(
    current: &MetahubManifest,
    incoming: &MetahubManifest,
    data: &UserData,
) -> Result<(), RuntimeError> {
    for collection in &data.collections {
        let previous = preset(current, &collection.preset_id)?;
        let next = preset(incoming, &collection.preset_id).map_err(|_| {
            RuntimeError::Conflict(format!(
                "update removes preset `{}` used by a collection",
                collection.preset_id
            ))
        })?;
        for old_field in &previous.fields {
            let new_field = next
                .fields
                .iter()
                .find(|field| field.id == old_field.id)
                .ok_or_else(|| {
                    RuntimeError::Conflict(format!(
                        "update removes field `{}` used by preset `{}`",
                        old_field.id, previous.id
                    ))
                })?;
            if old_field.field_type != new_field.field_type {
                return Err(RuntimeError::Conflict(format!(
                    "update changes the type of field `{}`",
                    old_field.id
                )));
            }
        }
        for record in data
            .specimens
            .iter()
            .filter(|record| record.collection_id == collection.id)
        {
            validate_specimen_values(next, &record.values, &record.photos).map_err(|error| {
                RuntimeError::Conflict(format!("existing records cannot use this update: {error}"))
            })?;
        }
    }
    Ok(())
}

fn validate_backup_archive(archive_bytes: &[u8]) -> Result<RestoredBackup, RuntimeError> {
    if archive_bytes.len() > MAX_BACKUP_ARCHIVE_BYTES {
        return Err(RuntimeError::InvalidBackup(format!(
            "archive exceeds the {MAX_BACKUP_ARCHIVE_BYTES}-byte limit"
        )));
    }
    let mut archive = ZipArchive::new(Cursor::new(archive_bytes))
        .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
    if archive.len() < 3 || archive.len() > MAX_BACKUP_ENTRIES {
        return Err(RuntimeError::InvalidBackup(
            "archive has an unsupported entry count".to_owned(),
        ));
    }
    validate_zip_directory_count(
        archive_bytes,
        archive.central_directory_start(),
        archive.len(),
    )
    .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
    let manifest_bytes = read_exact_zip_entry(&mut archive, 0, "manifest.json", 256 * 1024)?;
    let manifest: BackupManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
    if manifest.backup_schema_version != BACKUP_SCHEMA_VERSION {
        return Err(RuntimeError::InvalidBackup(format!(
            "unsupported backup schema version {}",
            manifest.backup_schema_version
        )));
    }
    if manifest.entries.len() != archive.len() - 1 {
        return Err(RuntimeError::InvalidBackup(
            "backup manifest does not describe every ZIP entry".to_owned(),
        ));
    }

    let mut entry_by_path = BTreeMap::new();
    let mut remaining = MAX_BACKUP_PAYLOAD_BYTES;
    for entry in &manifest.entries {
        remaining = remaining.checked_sub(entry.size_bytes).ok_or_else(|| {
            RuntimeError::InvalidBackup("backup exceeds the total unpacked size limit".to_owned())
        })?;
        if !is_safe_relative_path(&entry.path)
            || !is_lower_hex_digest(&entry.sha256)
            || entry.size_bytes == 0
        {
            return Err(RuntimeError::InvalidBackup(
                "backup contains an invalid entry descriptor".to_owned(),
            ));
        }
        if entry_by_path.insert(entry.path.as_str(), entry).is_some() {
            return Err(RuntimeError::InvalidBackup(
                "backup contains duplicate entry paths".to_owned(),
            ));
        }
    }
    let model_entry = entry_by_path
        .get(BACKUP_METAHUB_PATH)
        .ok_or_else(|| RuntimeError::InvalidBackup("backup is missing its metahub".to_owned()))?;
    if model_entry.size_bytes.saturating_add(remaining) < MAX_METAHUB_BYTES as u64 {
        return Err(RuntimeError::InvalidBackup(
            "backup exceeds the total catalog size limit".to_owned(),
        ));
    }
    let metahub_bytes = read_entry_at_path(&mut archive, model_entry, MAX_METAHUB_BYTES)?;
    let document = std::str::from_utf8(&metahub_bytes)
        .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
    let metahub = MetahubManifest::parse(document)
        .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
    let application = manifest.application;
    if application.schema_version != APPLICATION_DESCRIPTOR_SCHEMA_VERSION
        || application.id != COLLECTIONS_APPLICATION_ID
        || application.metahub_id != metahub.metahub_id
        || application.metahub_revision != metahub.revision
    {
        return Err(RuntimeError::InvalidBackup(
            "backup application does not match its metahub".to_owned(),
        ));
    }
    validate_application_labels(&application, &metahub)
        .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
    let data_entry = entry_by_path
        .get(BACKUP_DATA_PATH)
        .ok_or_else(|| RuntimeError::InvalidBackup("backup is missing user data".to_owned()))?;
    if data_entry.size_bytes > MAX_BACKUP_DATA_BYTES as u64 {
        return Err(RuntimeError::InvalidBackup(
            "backup user data exceeds its size limit".to_owned(),
        ));
    }
    let data_bytes = read_entry_at_path(&mut archive, data_entry, MAX_BACKUP_DATA_BYTES)?;
    let user_data: UserData = serde_json::from_slice(&data_bytes)
        .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
    validate_user_data_without_files(&user_data, &metahub)
        .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;

    let referenced_ids = referenced_photo_ids(&user_data);
    if entry_by_path.len() != referenced_ids.len() + 2 {
        return Err(RuntimeError::InvalidBackup(
            "backup contains undeclared or unreferenced files".to_owned(),
        ));
    }
    let mut media = BTreeMap::new();
    for photo_id in referenced_ids {
        let path = format!("media/{photo_id}");
        let entry = entry_by_path.get(path.as_str()).ok_or_else(|| {
            RuntimeError::InvalidBackup(format!("backup is missing photo `{photo_id}`"))
        })?;
        if entry.size_bytes > MAX_PHOTO_BYTES as u64 {
            return Err(RuntimeError::InvalidBackup(format!(
                "photo `{photo_id}` exceeds its size limit"
            )));
        }
        let bytes = read_entry_at_path(&mut archive, entry, MAX_PHOTO_BYTES)?;
        if entry.sha256 != photo_id {
            return Err(RuntimeError::InvalidBackup(format!(
                "photo `{photo_id}` does not match its content ID"
            )));
        }
        media.insert(photo_id, bytes);
    }
    Ok(RestoredBackup {
        application,
        metahub,
        metahub_bytes,
        user_data,
        media,
    })
}

fn validate_user_data_without_files(
    data: &UserData,
    metahub: &MetahubManifest,
) -> Result<(), RuntimeError> {
    if data.schema_version != USER_DATA_SCHEMA_VERSION {
        return Err(RuntimeError::InvalidBackup(
            "backup has an unsupported user-data schema version".to_owned(),
        ));
    }
    let mut collection_ids = BTreeMap::new();
    for collection in &data.collections {
        if collection.id.is_empty()
            || collection_ids
                .insert(collection.id.as_str(), collection)
                .is_some()
            || collection.name.trim().is_empty()
            || collection.name.chars().count() > MAX_COLLECTION_NAME_CHARS
        {
            return Err(RuntimeError::InvalidBackup(
                "backup collection identity or name is invalid".to_owned(),
            ));
        }
        preset(metahub, &collection.preset_id)?;
    }
    let mut specimen_ids = BTreeSet::new();
    for specimen in &data.specimens {
        if specimen.id.is_empty() || !specimen_ids.insert(specimen.id.as_str()) {
            return Err(RuntimeError::InvalidBackup(
                "backup specimen identity is empty or duplicated".to_owned(),
            ));
        }
        let collection = collection_ids
            .get(specimen.collection_id.as_str())
            .ok_or_else(|| {
                RuntimeError::InvalidBackup(format!(
                    "specimen `{}` references a missing collection",
                    specimen.id
                ))
            })?;
        if collection.preset_id != specimen.preset_id {
            return Err(RuntimeError::InvalidBackup(format!(
                "specimen `{}` preset does not match its collection",
                specimen.id
            )));
        }
        validate_specimen_values(
            preset(metahub, &specimen.preset_id)?,
            &specimen.values,
            &specimen.photos,
        )
        .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
        validate_photo_refs(&specimen.photos)
            .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
    }
    Ok(())
}

fn read_exact_zip_entry<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    index: usize,
    expected_path: &str,
    max_bytes: usize,
) -> Result<Vec<u8>, RuntimeError> {
    let file = archive
        .by_index(index)
        .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
    validate_zip_path(&file, expected_path)?;
    let declared_size = file.size();
    if declared_size > max_bytes as u64 {
        return Err(RuntimeError::InvalidBackup(format!(
            "entry `{expected_path}` exceeds its size limit"
        )));
    }
    let mut bytes = Vec::with_capacity(declared_size as usize);
    file.take(max_bytes as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
    if bytes.len() > max_bytes || bytes.len() as u64 != declared_size {
        return Err(RuntimeError::InvalidBackup(format!(
            "entry `{expected_path}` has an invalid or over-limit size"
        )));
    }
    Ok(bytes)
}

fn read_entry_at_path<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    descriptor: &BackupEntry,
    max_bytes: usize,
) -> Result<Vec<u8>, RuntimeError> {
    for index in 1..archive.len() {
        let file = archive
            .by_index(index)
            .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
        if file.name() != descriptor.path {
            continue;
        }
        validate_zip_path(&file, &descriptor.path)?;
        if descriptor.size_bytes > max_bytes as u64 || file.size() > max_bytes as u64 {
            return Err(RuntimeError::InvalidBackup(format!(
                "entry `{}` exceeds its size limit",
                descriptor.path
            )));
        }
        if file.size() != descriptor.size_bytes {
            return Err(RuntimeError::InvalidBackup(format!(
                "entry `{}` has a size mismatch",
                descriptor.path
            )));
        }
        let mut bytes = Vec::with_capacity(descriptor.size_bytes as usize);
        file.take(descriptor.size_bytes + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
        if bytes.len() > max_bytes || bytes.len() as u64 != descriptor.size_bytes {
            return Err(RuntimeError::InvalidBackup(format!(
                "entry `{}` has a size mismatch",
                descriptor.path
            )));
        }
        if sha256_hex(&bytes) != descriptor.sha256 {
            return Err(RuntimeError::InvalidBackup(format!(
                "entry `{}` has a checksum mismatch",
                descriptor.path
            )));
        }
        return Ok(bytes);
    }
    Err(RuntimeError::InvalidBackup(format!(
        "backup is missing entry `{}`",
        descriptor.path
    )))
}

fn validate_zip_path<R: Read>(
    file: &zip::read::ZipFile<'_, R>,
    expected_path: &str,
) -> Result<(), RuntimeError> {
    if file.is_dir() || file.is_symlink() || file.encrypted() {
        return Err(RuntimeError::InvalidBackup(format!(
            "entry `{expected_path}` is a directory, symlink, or encrypted"
        )));
    }
    file.enclosed_name().ok_or_else(|| {
        RuntimeError::InvalidBackup(format!("entry `{expected_path}` has an unsafe path"))
    })?;
    if file.name() != expected_path {
        return Err(RuntimeError::InvalidBackup(format!(
            "expected entry `{expected_path}`, found `{}`",
            file.name()
        )));
    }
    Ok(())
}

fn preset<'a>(metahub: &'a MetahubManifest, preset_id: &str) -> Result<&'a Preset, RuntimeError> {
    metahub
        .presets
        .iter()
        .find(|preset| preset.id == preset_id)
        .ok_or_else(|| RuntimeError::InvalidInput(format!("unknown preset `{preset_id}`")))
}

fn referenced_photo_ids(data: &UserData) -> BTreeSet<String> {
    data.specimens
        .iter()
        .flat_map(|specimen| specimen.photos.iter().map(|photo| photo.id.clone()))
        .collect()
}

fn installed_metahub_path(root: &Path, id: &str, revision: &str) -> PathBuf {
    // Encode contract tokens as filesystem components independent of Windows
    // case folding, reserved names, and special components such as `..`.
    let encode = |token: &str| {
        token
            .bytes()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    };
    root.join("metahubs")
        .join(encode(id))
        .join(encode(revision))
        .join("metahub.json")
}

fn media_path(root: &Path, id: &str) -> Result<PathBuf, RuntimeError> {
    if !is_lower_hex_digest(id) {
        return Err(RuntimeError::InvalidInput(
            "photo ID is not a lowercase SHA-256 digest".to_owned(),
        ));
    }
    Ok(root.join("media").join(id))
}

fn write_immutable_metahub(
    root: &Path,
    metahub: &MetahubManifest,
    bytes: &[u8],
) -> Result<(), RuntimeError> {
    let path = installed_metahub_path(root, &metahub.metahub_id, &metahub.revision);
    if path.exists() {
        let existing = fs::read(path)?;
        if existing != bytes {
            return Err(RuntimeError::Conflict(
                "immutable metahub revision already exists with different contents".to_owned(),
            ));
        }
        return Ok(());
    }
    write_new_file(&path, bytes)
}

fn sync_parent(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        File::open(parent)?.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn create_storage_directory(path: &Path) -> std::io::Result<()> {
    if path.is_dir() || path.as_os_str().is_empty() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        create_storage_directory(parent)?;
    }
    match fs::create_dir(path) {
        Ok(()) => sync_parent(path),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && path.is_dir() => Ok(()),
        Err(error) => Err(error),
    }
}

fn write_new_file(path: &Path, bytes: &[u8]) -> Result<(), RuntimeError> {
    if let Some(parent) = path.parent() {
        create_storage_directory(parent)?;
    }
    let temp_path = path.with_extension(format!(
        "{}.stage-{}-{}",
        path.extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("data"),
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp_path)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    match written.and_then(|()| fs::rename(&temp_path, path)) {
        Ok(()) => Ok(sync_parent(path)?),
        Err(error) => {
            let _ = fs::remove_file(&temp_path);
            Err(RuntimeError::Io(error))
        }
    }
}

fn persist_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), RuntimeError> {
    let bytes =
        serde_json::to_vec(value).map_err(|error| RuntimeError::InvalidJson(error.to_string()))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let next = sibling_path(path, "next");
    let previous = sibling_path(path, "previous");
    {
        let mut file = File::create(&next)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
    }
    if path.exists() {
        if previous.exists() {
            fs::remove_file(&previous)?;
        }
        fs::rename(path, &previous)?;
    }
    if let Err(error) = sync_parent(path).and_then(|()| fs::rename(&next, path)) {
        if previous.exists() && !path.exists() {
            let _ = fs::rename(&previous, path);
        }
        let _ = fs::remove_file(&next);
        return Err(RuntimeError::Io(error));
    }
    if let Err(error) = sync_parent(path) {
        if previous.exists() {
            let _ = fs::rename(&previous, path);
        } else {
            let _ = fs::remove_file(path);
        }
        let _ = sync_parent(path);
        return Err(error.into());
    }
    if previous.exists() {
        let _ = fs::remove_file(previous);
    }
    Ok(())
}

fn recover_atomic_file(path: &Path) -> Result<(), RuntimeError> {
    let next = sibling_path(path, "next");
    let previous = sibling_path(path, "previous");
    if path.exists() {
        if previous.exists() {
            fs::remove_file(previous)?;
        }
        if next.exists() {
            fs::remove_file(next)?;
        }
        return Ok(());
    }
    if previous.exists() {
        fs::rename(previous, path)?;
    }
    if next.exists() {
        fs::remove_file(next)?;
    }
    Ok(sync_parent(path)?)
}

fn sibling_path(path: &Path, suffix: &str) -> PathBuf {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("state.json");
    path.with_file_name(format!("{file_name}.{suffix}"))
}

fn write_zip_entry(
    writer: &mut ZipWriter<Cursor<Vec<u8>>>,
    path: &str,
    bytes: &[u8],
    options: SimpleFileOptions,
) -> Result<(), RuntimeError> {
    writer
        .start_file(path, options)
        .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))?;
    writer
        .write_all(bytes)
        .map_err(|error| RuntimeError::InvalidBackup(error.to_string()))
}

fn is_safe_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains(':')
        && !path
            .bytes()
            .any(|byte| byte == 0 || byte.is_ascii_control())
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn is_lower_hex_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn new_id(prefix: &str) -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{timestamp:x}-{sequence:x}")
}

pub fn normalize_search_text(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .map(|character| match character {
            'ё' => 'е',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::io::Write;
    use universo_distribution_package::{
        MetahubReference, PackageManifest, PayloadEntry, APPLICATION_CAPABILITY,
        CONTAINER_SCHEMA_VERSION, METAHUB_CAPABILITY,
    };
    use zip::write::SimpleFileOptions;

    const METAHUB_DOCUMENT: &str = include_str!("../../../metahubs/collections-basic/metahub.json");

    fn application() -> ApplicationDescriptor {
        ApplicationDescriptor {
            schema_version: 1,
            id: COLLECTIONS_APPLICATION_ID.to_owned(),
            metahub_id: "org.universo.collections".to_owned(),
            metahub_revision: "1.0.0".to_owned(),
            labels: BTreeMap::from([
                ("en".to_owned(), "Collections".to_owned()),
                ("ru".to_owned(), "Коллекции".to_owned()),
            ]),
        }
    }

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "universo-collections-runtime-test-{}-{}",
                std::process::id(),
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn open_store(directory: &TestDirectory) -> CatalogStore {
        CatalogStore::open(&directory.0, METAHUB_DOCUMENT, application()).unwrap()
    }

    fn default_values(name: &str) -> BTreeMap<String, Value> {
        BTreeMap::from([
            ("name".to_owned(), Value::String(name.to_owned())),
            ("year".to_owned(), Value::from(1990)),
            (
                "notes".to_owned(),
                Value::String("first specimen".to_owned()),
            ),
        ])
    }

    fn package_archive(
        metahub_document: &str,
        profile: PackageProfile,
        package_id: &str,
        package_revision: &str,
    ) -> Vec<u8> {
        let metahub = MetahubManifest::parse(metahub_document).unwrap();
        let path = format!(
            "payload/metahubs/{}/{}/metahub.json",
            metahub.metahub_id, metahub.revision
        );
        let application = if profile == PackageProfile::Distribution {
            let mut application = application();
            application.metahub_revision = metahub.revision.clone();
            Some(application)
        } else {
            None
        };
        let required_capabilities = if profile == PackageProfile::Distribution {
            vec![
                METAHUB_CAPABILITY.to_owned(),
                APPLICATION_CAPABILITY.to_owned(),
            ]
        } else {
            vec![METAHUB_CAPABILITY.to_owned()]
        };
        let manifest = PackageManifest {
            container_schema_version: CONTAINER_SCHEMA_VERSION,
            package_id: package_id.to_owned(),
            package_revision: package_revision.to_owned(),
            profile,
            required_capabilities,
            metahub: MetahubReference {
                id: metahub.metahub_id,
                revision: metahub.revision,
                entry_path: path.clone(),
            },
            application,
            entries: vec![PayloadEntry {
                path: path.clone(),
                size_bytes: metahub_document.len() as u64,
                sha256: sha256_hex(metahub_document.as_bytes()),
            }],
        };
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        writer.start_file("manifest.json", options).unwrap();
        writer
            .write_all(&serde_json::to_vec(&manifest).unwrap())
            .unwrap();
        writer.start_file(path, options).unwrap();
        writer.write_all(metahub_document.as_bytes()).unwrap();
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn creates_collections_and_keeps_duplicate_specimens_independent() {
        let directory = TestDirectory::new();
        let mut store = open_store(&directory);
        let collection = store.add_collection("Мои монеты", "coins").unwrap();
        let first = store
            .save_specimen(
                None,
                &collection.id,
                default_values("Один рубль"),
                Vec::new(),
            )
            .unwrap();
        let second = store
            .save_specimen(
                None,
                &collection.id,
                default_values("Один рубль"),
                Vec::new(),
            )
            .unwrap();

        assert_ne!(first.id, second.id);
        assert_eq!(store.snapshot().user_data.specimens.len(), 2);
        store.delete_specimen(&first.id).unwrap();
        assert_eq!(store.snapshot().user_data.specimens, vec![second]);
    }

    #[test]
    fn persists_collection_and_specimen_across_reopen() {
        let directory = TestDirectory::new();
        let collection_id;
        let specimen_id;
        {
            let mut store = open_store(&directory);
            let collection = store.add_collection("Боны", "banknotes").unwrap();
            let specimen = store
                .save_specimen(None, &collection.id, default_values("Купюра"), Vec::new())
                .unwrap();
            collection_id = collection.id;
            specimen_id = specimen.id;
        }
        let reopened = open_store(&directory);
        let snapshot = reopened.snapshot();

        assert_eq!(snapshot.user_data.collections[0].id, collection_id);
        assert_eq!(snapshot.user_data.specimens[0].id, specimen_id);
        assert_eq!(snapshot.install_state.active_metahub_revision, "1.0.0");
    }

    #[test]
    fn refuses_a_second_profile_owner_until_the_first_closes() {
        let directory = TestDirectory::new();
        let mut first = open_store(&directory);
        first.add_collection("Монеты", "coins").unwrap();
        assert!(matches!(
            CatalogStore::open(&directory.0, METAHUB_DOCUMENT, application()),
            Err(RuntimeError::Conflict(_))
        ));
        drop(first);
        assert_eq!(
            open_store(&directory)
                .snapshot()
                .user_data
                .collections
                .len(),
            1
        );
    }

    #[test]
    fn refuses_a_save_that_would_make_the_catalog_too_large_to_back_up() {
        let directory = TestDirectory::new();
        let mut store = open_store(&directory);
        let collection = store.add_collection("Монеты", "coins").unwrap();
        let photos = (0..21)
            .map(|index| {
                let id = format!("{index:064x}");
                let path = media_path(&directory.0, &id).unwrap();
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                File::create(path)
                    .unwrap()
                    .set_len(MAX_PHOTO_BYTES as u64)
                    .unwrap();
                PhotoRef {
                    id,
                    name: format!("{index}.png"),
                    mime_type: "image/png".to_owned(),
                }
            })
            .collect();
        let before = store.snapshot();
        let error = store
            .save_specimen(None, &collection.id, default_values("Монета"), photos)
            .unwrap_err();
        assert!(error.to_string().contains("лимит размера резервной копии"));
        assert_eq!(store.snapshot(), before);
    }

    #[test]
    fn copies_and_reads_photo_content_by_digest() {
        let directory = TestDirectory::new();
        let store = open_store(&directory);
        let bytes = b"small test image bytes";
        let photo = store.store_photo("coin.png", "image/png", bytes).unwrap();

        assert_eq!(store.read_photo(&photo.id).unwrap(), bytes);
        assert!(directory.0.join("media").join(photo.id).is_file());
    }

    #[test]
    fn rejects_invalid_record_values_and_unknown_fields() {
        let directory = TestDirectory::new();
        let mut store = open_store(&directory);
        let collection = store.add_collection("Марки", "stamps").unwrap();
        let missing_name = BTreeMap::from([("year".to_owned(), Value::from(2001))]);
        assert!(store
            .save_specimen(None, &collection.id, missing_name, Vec::new())
            .is_err());
        let unknown_field = BTreeMap::from([
            ("name".to_owned(), Value::String("Марка".to_owned())),
            (
                "script".to_owned(),
                Value::String("not executed".to_owned()),
            ),
        ]);
        assert!(store
            .save_specimen(None, &collection.id, unknown_field, Vec::new())
            .is_err());
    }

    #[test]
    fn normalizes_case_and_the_cyrillic_yo_pair_for_search() {
        assert_eq!(normalize_search_text("Ёжик"), normalize_search_text("ежик"));
        assert_eq!(
            normalize_search_text("RUSSIA"),
            normalize_search_text("russia")
        );
        let directory = TestDirectory::new();
        let mut store = open_store(&directory);
        let collection = store.add_collection("Монеты", "coins").unwrap();
        store
            .save_specimen(None, &collection.id, default_values("Ёжик"), Vec::new())
            .unwrap();
        assert_eq!(store.search_specimens("ежик", None, None).len(), 1);
        assert!(store.search_specimens("1990", None, None).is_empty());
    }

    #[test]
    fn backup_round_trip_restores_records_and_media() {
        let directory = TestDirectory::new();
        let backup_path = TestDirectory::new();
        let mut original = open_store(&directory);
        let collection = original.add_collection("Марки", "stamps").unwrap();
        let photo = original
            .store_photo("stamp.png", "image/png", b"backup photo bytes")
            .unwrap();
        original
            .save_specimen(
                None,
                &collection.id,
                default_values("Почтовая марка"),
                vec![photo.clone()],
            )
            .unwrap();
        let mut document: Value = serde_json::from_str(METAHUB_DOCUMENT).unwrap();
        document["revision"] = Value::from("1.1.0");
        let package = package_archive(
            &document.to_string(),
            PackageProfile::Distribution,
            "collections",
            "1.1.0",
        );
        original.install_package(&package).unwrap();
        let backup = original.create_backup().unwrap();

        let mut restored = open_store(&backup_path);
        restored.restore_backup(&backup).unwrap();

        assert_eq!(restored.snapshot().user_data, original.snapshot().user_data);
        assert_eq!(restored.snapshot().metahub, original.snapshot().metahub);
        assert_eq!(
            restored.read_photo(&photo.id).unwrap(),
            b"backup photo bytes"
        );
        document["revision"] = Value::from("1.2.0");
        let advanced = package_archive(
            &document.to_string(),
            PackageProfile::Distribution,
            "collections",
            "1.2.0",
        );
        restored.install_package(&advanced).unwrap();
        restored.restore_backup(&backup).unwrap();
        drop(restored);
        assert_eq!(
            open_store(&backup_path).snapshot().metahub,
            original.snapshot().metahub
        );

        let conflict = TestDirectory::new();
        let mut conflicting_store = open_store(&conflict);
        document["revision"] = Value::from("1.1.0");
        document["presets"][0]["labels"]["ru"] = Value::from("Другой ярлык");
        let different = package_archive(
            &document.to_string(),
            PackageProfile::Distribution,
            "collections",
            "1.1.0",
        );
        conflicting_store.install_package(&different).unwrap();
        let before = conflicting_store.snapshot();
        assert!(matches!(
            conflicting_store.restore_backup(&backup),
            Err(RuntimeError::Conflict(_))
        ));
        assert_eq!(conflicting_store.snapshot(), before);
    }

    #[test]
    fn rejects_corrupt_backup_without_changing_user_data() {
        let directory = TestDirectory::new();
        let source = TestDirectory::new();
        let mut store = open_store(&directory);
        let collection = store.add_collection("Монеты", "coins").unwrap();
        store
            .save_specimen(None, &collection.id, default_values("Тест"), Vec::new())
            .unwrap();
        let before = store.snapshot().user_data;
        let backup_source = open_store(&source);
        let valid = backup_source.create_backup().unwrap();
        let mut corrupt = valid;
        let middle = corrupt.len() / 2;
        corrupt[middle] ^= 0x80;

        assert!(store.restore_backup(&corrupt).is_err());
        assert_eq!(store.snapshot().user_data, before);
    }

    #[test]
    fn rejects_updates_that_remove_a_field_used_by_existing_collection() {
        let current = MetahubManifest::parse(METAHUB_DOCUMENT).unwrap();
        let mut incoming = current.clone();
        incoming.presets[0]
            .fields
            .retain(|field| field.id != "year");
        let data = UserData {
            schema_version: USER_DATA_SCHEMA_VERSION,
            collections: vec![Collection {
                id: "collection-one".to_owned(),
                name: "Coins".to_owned(),
                preset_id: "coins".to_owned(),
            }],
            specimens: Vec::new(),
        };

        assert!(validate_compatible_update(&current, &incoming, &data).is_err());
    }

    #[test]
    fn installs_distribution_idempotently_and_registers_metahub_only_without_app() {
        let directory = TestDirectory::new();
        let mut store = open_store(&directory);
        let distribution = package_archive(
            METAHUB_DOCUMENT,
            PackageProfile::Distribution,
            "collections",
            "1.0.1",
        );
        assert_eq!(
            store.install_package(&distribution).unwrap(),
            InstallOutcome::Installed
        );
        assert_eq!(
            store.install_package(&distribution).unwrap(),
            InstallOutcome::AlreadyInstalled
        );

        let metahub_only = package_archive(
            METAHUB_DOCUMENT,
            PackageProfile::MetahubOnly,
            "metahub-only",
            "1.0.0",
        );
        let applications_before = store.snapshot().install_state.applications;
        assert_eq!(
            store.install_package(&metahub_only).unwrap(),
            InstallOutcome::MetahubRegistered
        );
        assert_eq!(
            store.snapshot().install_state.applications,
            applications_before
        );
        assert_eq!(
            store.snapshot().install_state.active_application_id,
            COLLECTIONS_APPLICATION_ID
        );
    }

    #[test]
    fn compatible_metahub_update_preserves_existing_user_data() {
        let directory = TestDirectory::new();
        let mut store = open_store(&directory);
        let collection = store.add_collection("Монеты", "coins").unwrap();
        store
            .save_specimen(
                None,
                &collection.id,
                default_values("Денежный знак"),
                Vec::new(),
            )
            .unwrap();
        let before = store.snapshot().user_data;

        let mut document: Value = serde_json::from_str(METAHUB_DOCUMENT).unwrap();
        document["revision"] = Value::String("1.1.0".to_owned());
        document["presets"][0]["fields"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "id": "mint",
                "type": "text",
                "labels": { "en": "Mint", "ru": "Монетный двор" },
                "required": false,
                "searchable": false
            }));
        let updated_document = serde_json::to_string(&document).unwrap();
        let package = package_archive(
            &updated_document,
            PackageProfile::Distribution,
            "collections",
            "1.1.0",
        );

        assert_eq!(
            store.install_package(&package).unwrap(),
            InstallOutcome::Installed
        );
        assert_eq!(store.snapshot().user_data, before);
        assert_eq!(
            store.snapshot().install_state.active_metahub_revision,
            "1.1.0"
        );
    }

    #[test]
    fn incompatible_update_leaves_active_revision_and_user_data_untouched() {
        let directory = TestDirectory::new();
        let mut store = open_store(&directory);
        let collection = store.add_collection("Монеты", "coins").unwrap();
        store
            .save_specimen(None, &collection.id, default_values("Монета"), Vec::new())
            .unwrap();
        let before = store.snapshot();

        let mut document: Value = serde_json::from_str(METAHUB_DOCUMENT).unwrap();
        document["revision"] = Value::String("2.0.0".to_owned());
        document["presets"][0]["fields"]
            .as_array_mut()
            .unwrap()
            .retain(|field| field["id"] != "year");
        let updated_document = serde_json::to_string(&document).unwrap();
        let package = package_archive(
            &updated_document,
            PackageProfile::Distribution,
            "collections",
            "2.0.0",
        );

        assert!(store.install_package(&package).is_err());
        assert_eq!(store.snapshot(), before);
    }

    #[test]
    fn recovery_restores_previous_snapshot_after_interrupted_replace() {
        let directory = TestDirectory::new();
        let path = directory.0.join("state.json");
        fs::write(sibling_path(&path, "previous"), b"{\"version\":1}").unwrap();
        fs::write(sibling_path(&path, "next"), b"{\"version\":2}").unwrap();

        recover_atomic_file(&path).unwrap();

        assert_eq!(fs::read(path).unwrap(), b"{\"version\":1}");
        assert!(!sibling_path(&directory.0.join("state.json"), "next").exists());
    }
}
