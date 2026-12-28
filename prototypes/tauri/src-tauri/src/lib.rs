use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Manager, State};
use universo_collections_runtime::{
    CatalogSnapshot, CatalogStore, Collection, InstallOutcome, PhotoRef, Specimen,
};
use universo_distribution_package::ApplicationDescriptor;

const INITIAL_METAHUB: &str = include_str!("../../../../metahubs/collections-basic/metahub.json");

struct RuntimeState(Mutex<CatalogStore>);

#[tauri::command]
fn get_snapshot(state: State<'_, RuntimeState>) -> Result<CatalogSnapshot, String> {
    let store = state
        .0
        .lock()
        .map_err(|_| "Локальное хранилище занято после внутренней ошибки".to_owned())?;
    Ok(store.snapshot())
}

#[tauri::command]
fn add_collection(
    name: String,
    preset_id: String,
    state: State<'_, RuntimeState>,
) -> Result<Collection, String> {
    state
        .0
        .lock()
        .map_err(|_| "Локальное хранилище занято после внутренней ошибки".to_owned())?
        .add_collection(&name, &preset_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn rename_collection(
    collection_id: String,
    name: String,
    state: State<'_, RuntimeState>,
) -> Result<Collection, String> {
    state
        .0
        .lock()
        .map_err(|_| "Локальное хранилище занято после внутренней ошибки".to_owned())?
        .rename_collection(&collection_id, &name)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn delete_collection(collection_id: String, state: State<'_, RuntimeState>) -> Result<(), String> {
    state
        .0
        .lock()
        .map_err(|_| "Локальное хранилище занято после внутренней ошибки".to_owned())?
        .delete_collection(&collection_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn save_specimen(
    specimen_id: Option<String>,
    collection_id: String,
    values: BTreeMap<String, Value>,
    photos: Vec<PhotoRef>,
    state: State<'_, RuntimeState>,
) -> Result<Specimen, String> {
    state
        .0
        .lock()
        .map_err(|_| "Локальное хранилище занято после внутренней ошибки".to_owned())?
        .save_specimen(specimen_id.as_deref(), &collection_id, values, photos)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn delete_specimen(specimen_id: String, state: State<'_, RuntimeState>) -> Result<(), String> {
    state
        .0
        .lock()
        .map_err(|_| "Локальное хранилище занято после внутренней ошибки".to_owned())?
        .delete_specimen(&specimen_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn store_photo(
    name: String,
    mime_type: String,
    bytes: Vec<u8>,
    state: State<'_, RuntimeState>,
) -> Result<PhotoRef, String> {
    state
        .0
        .lock()
        .map_err(|_| "Локальное хранилище занято после внутренней ошибки".to_owned())?
        .store_photo(&name, &mime_type, &bytes)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn read_photo(photo_id: String, state: State<'_, RuntimeState>) -> Result<Vec<u8>, String> {
    state
        .0
        .lock()
        .map_err(|_| "Локальное хранилище занято после внутренней ошибки".to_owned())?
        .read_photo(&photo_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn create_backup(state: State<'_, RuntimeState>) -> Result<Vec<u8>, String> {
    state
        .0
        .lock()
        .map_err(|_| "Локальное хранилище занято после внутренней ошибки".to_owned())?
        .create_backup()
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn save_backup(app: tauri::AppHandle, state: State<'_, RuntimeState>) -> Result<String, String> {
    let bytes = state
        .0
        .lock()
        .map_err(|_| "Локальное хранилище занято после внутренней ошибки".to_owned())?
        .create_backup()
        .map_err(|error| error.to_string())?;
    let download_dir = app
        .path()
        .download_dir()
        .map_err(|error| error.to_string())?;
    std::fs::create_dir_all(&download_dir).map_err(|error| error.to_string())?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let file_name = format!("universo-collections-backup-{timestamp}.upbackup");
    let destination = download_dir.join(&file_name);
    let temporary = download_dir.join(format!(".{file_name}.tmp"));

    if let Err(error) =
        std::fs::write(&temporary, bytes).and_then(|()| std::fs::rename(&temporary, &destination))
    {
        let _ = std::fs::remove_file(&temporary);
        return Err(error.to_string());
    }

    Ok(file_name)
}

#[tauri::command]
fn restore_backup(
    request: tauri::ipc::Request<'_>,
    state: State<'_, RuntimeState>,
) -> Result<CatalogSnapshot, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("Не удалось прочитать файл резервной копии".to_owned());
    };
    state
        .0
        .lock()
        .map_err(|_| "Локальное хранилище занято после внутренней ошибки".to_owned())?
        .restore_backup(bytes)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn install_package(
    bytes: Vec<u8>,
    state: State<'_, RuntimeState>,
) -> Result<InstallOutcome, String> {
    state
        .0
        .lock()
        .map_err(|_| "Локальное хранилище занято после внутренней ошибки".to_owned())?
        .install_package(&bytes)
        .map_err(|error| error.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let initial_application = ApplicationDescriptor {
                schema_version: 1,
                id: universo_collections_runtime::COLLECTIONS_APPLICATION_ID.to_owned(),
                metahub_id: "org.universo.collections".to_owned(),
                metahub_revision: "1.0.0".to_owned(),
                labels: BTreeMap::from([
                    ("en".to_owned(), "Collections".to_owned()),
                    ("ru".to_owned(), "Управление коллекциями".to_owned()),
                ]),
            };
            let store = CatalogStore::open(data_dir, INITIAL_METAHUB, initial_application)?;
            app.manage(RuntimeState(Mutex::new(store)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            add_collection,
            rename_collection,
            delete_collection,
            save_specimen,
            delete_specimen,
            store_photo,
            read_photo,
            create_backup,
            save_backup,
            restore_backup,
            install_package
        ])
        .run(tauri::generate_context!())
        .expect("failed to start the Collections desktop test app");
}
