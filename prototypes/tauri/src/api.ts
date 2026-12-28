import { invoke } from "@tauri-apps/api/core";
import metahubDocument from "../../../metahubs/collections-basic/metahub.json?raw";

export type FieldType =
  | "text"
  | "integer"
  | "decimal"
  | "date"
  | "multiline"
  | "boolean"
  | "images";

export type MetahubField = {
  id: string;
  type: FieldType;
  labels: Record<string, string>;
  required: boolean;
  searchable: boolean;
};

export type MetahubPreset = {
  id: string;
  labels: Record<string, string>;
  fields: MetahubField[];
};

export type Metahub = {
  schema_version: number;
  metahub_id: string;
  revision: string;
  default_locale: string;
  presets: MetahubPreset[];
};

export type Collection = {
  id: string;
  name: string;
  preset_id: string;
};

export type PhotoRef = {
  id: string;
  name: string;
  mime_type: string;
};

export type Specimen = {
  id: string;
  collection_id: string;
  preset_id: string;
  values: Record<string, string | number | boolean | null>;
  photos: PhotoRef[];
};

export type ApplicationDescriptor = {
  schema_version: number;
  id: string;
  metahub_id: string;
  metahub_revision: string;
  labels: Record<string, string>;
};

export type InstallState = {
  schema_version: number;
  applications: ApplicationDescriptor[];
  metahubs: Array<{ id: string; revision: string; sha256: string }>;
  packages: Array<{
    package_id: string;
    package_revision: string;
    archive_sha256: string;
  }>;
  active_application_id: string;
  active_metahub_id: string;
  active_metahub_revision: string;
};

export type CatalogSnapshot = {
  install_state: InstallState;
  metahub: Metahub;
  user_data: {
    schema_version: number;
    collections: Collection[];
    specimens: Specimen[];
  };
};

export type BackupArtifact = {
  bytes: Uint8Array;
  fileName: string;
  mimeType: string;
  previewOnly: boolean;
};

const applicationId = "org.universo.collections.desktop";
const isDesktop = "__TAURI_INTERNALS__" in window;
const metahub = JSON.parse(metahubDocument) as Metahub;
const databaseName = "universo-collections-browser-preview";
const stateKey = "catalog-snapshot";
const previewBackupFormat = "universo-collections-browser-preview-backup";

type PreviewDatabase = {
  snapshot: CatalogSnapshot;
};

type StoredMedia = {
  id: string;
  bytes: number[];
};

let databasePromise: Promise<IDBDatabase> | undefined;

function openDatabase(): Promise<IDBDatabase> {
  if (databasePromise) return databasePromise;
  databasePromise = new Promise((resolve, reject) => {
    const request = indexedDB.open(databaseName, 1);
    request.onupgradeneeded = () => {
      const database = request.result;
      if (!database.objectStoreNames.contains("state")) {
        database.createObjectStore("state", { keyPath: "key" });
      }
      if (!database.objectStoreNames.contains("media")) {
        database.createObjectStore("media", { keyPath: "id" });
      }
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error ?? new Error("Не удалось открыть хранилище браузера"));
  });
  return databasePromise;
}

function requestResult<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error ?? new Error("Ошибка локального хранилища"));
  });
}

function transactionDone(transaction: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = () => resolve();
    transaction.onabort = () => reject(transaction.error ?? new Error("Операция отменена"));
    transaction.onerror = () => reject(transaction.error ?? new Error("Ошибка транзакции"));
  });
}

function freshSnapshot(): CatalogSnapshot {
  const app: ApplicationDescriptor = {
    schema_version: 1,
    id: applicationId,
    metahub_id: metahub.metahub_id,
    metahub_revision: metahub.revision,
    labels: { en: "Collections", ru: "Управление коллекциями" },
  };
  return {
    install_state: {
      schema_version: 1,
      applications: [app],
      metahubs: [
        {
          id: metahub.metahub_id,
          revision: metahub.revision,
          sha256: "browser-preview",
        },
      ],
      packages: [],
      active_application_id: app.id,
      active_metahub_id: metahub.metahub_id,
      active_metahub_revision: metahub.revision,
    },
    metahub,
    user_data: { schema_version: 1, collections: [], specimens: [] },
  };
}

async function readPreviewSnapshot(): Promise<CatalogSnapshot> {
  const database = await openDatabase();
  const transaction = database.transaction("state", "readonly");
  const stored = await requestResult(
    transaction.objectStore("state").get(stateKey) as IDBRequest<
      { key: string; snapshot: CatalogSnapshot } | undefined
    >,
  );
  await transactionDone(transaction);
  return stored?.snapshot ?? freshSnapshot();
}

async function updatePreview(
  updater: (snapshot: CatalogSnapshot) => CatalogSnapshot,
): Promise<CatalogSnapshot> {
  const database = await openDatabase();
  return new Promise((resolve, reject) => {
    const transaction = database.transaction("state", "readwrite");
    const store = transaction.objectStore("state");
    const request = store.get(stateKey);
    let next: CatalogSnapshot;
    transaction.oncomplete = () => resolve(next);
    transaction.onabort = () => reject(transaction.error ?? new Error("Запись каталога отменена"));
    request.onsuccess = () => {
      try {
        next = updater(request.result?.snapshot ?? freshSnapshot());
        store.put({ key: stateKey, snapshot: next });
      } catch (error) {
        reject(error);
        transaction.abort();
      }
    };
  });
}

function collectionName(name: string): string {
  const trimmed = name.trim();
  if (!trimmed || [...trimmed].length > 128) {
    throw new Error("Название коллекции должно содержать от 1 до 128 символов");
  }
  return trimmed;
}

function newId(prefix: string): string {
  return `${prefix}-${crypto.randomUUID()}`;
}

function normalizeText(value: string): string {
  return value
    .toLowerCase()
    .replaceAll("ё", "е");
}

function validateDraft(
  snapshot: CatalogSnapshot,
  collectionId: string,
  values: Specimen["values"],
  photos: PhotoRef[],
): Collection {
  const collection = snapshot.user_data.collections.find((item) => item.id === collectionId);
  if (!collection) throw new Error("Выбранная коллекция больше не существует");
  const preset = snapshot.metahub.presets.find((item) => item.id === collection.preset_id);
  if (!preset) throw new Error("Пресет коллекции отсутствует в активном метахабе");
  for (const [key, value] of Object.entries(values)) {
    const field = preset.fields.find((item) => item.id === key);
    if (!field || field.type === "images") {
      throw new Error(`Поле «${key}» не поддерживается активным пресетом`);
    }
    if (value !== null && value !== undefined) {
      if (
        (field.type === "text" || field.type === "multiline" || field.type === "date") &&
        typeof value !== "string"
      ) {
        throw new Error(`Проверьте поле «${field.labels.ru ?? field.id}»`);
      }
      if ((field.type === "integer" || field.type === "decimal") && typeof value !== "number") {
        throw new Error(`Проверьте поле «${field.labels.ru ?? field.id}»`);
      }
      if (field.type === "boolean" && typeof value !== "boolean") {
        throw new Error(`Проверьте поле «${field.labels.ru ?? field.id}»`);
      }
    }
  }
  for (const field of preset.fields) {
    const value = values[field.id];
    if (field.required && field.type === "images" && photos.length === 0) {
      throw new Error(`Добавьте фото: «${field.labels.ru ?? field.id}»`);
    }
    if (
      field.required &&
      field.type !== "images" &&
      (value === null || value === undefined || (typeof value === "string" && !value.trim()))
    ) {
      throw new Error(`Заполните поле «${field.labels.ru ?? field.id}»`);
    }
    if (field.id === "name" && typeof value === "string" && value.trim().length > 256) {
      throw new Error("Название не должно быть длиннее 256 символов");
    }
  }
  return collection;
}

async function previewStorePhoto(file: File): Promise<PhotoRef> {
  if (!["image/jpeg", "image/png", "image/webp", "image/gif"].includes(file.type)) {
    throw new Error("Поддерживаются изображения JPEG, PNG, WebP и GIF");
  }
  if (file.size === 0 || file.size > 25 * 1024 * 1024) {
    throw new Error("Размер фото должен быть от 1 байта до 25 МиБ");
  }
  const bytes = new Uint8Array(await file.arrayBuffer());
  const hash = new Uint8Array(
    await crypto.subtle.digest("SHA-256", bytes.slice().buffer as ArrayBuffer),
  );
  const id = Array.from(hash, (byte) => byte.toString(16).padStart(2, "0")).join("");
  const database = await openDatabase();
  const transaction = database.transaction("media", "readwrite");
  transaction.objectStore("media").put({ id, bytes: Array.from(bytes) } satisfies StoredMedia);
  await transactionDone(transaction);
  return { id, name: file.name, mime_type: file.type };
}

async function previewReadPhoto(photoId: string): Promise<Uint8Array> {
  const database = await openDatabase();
  const transaction = database.transaction("media", "readonly");
  const stored = await requestResult(
    transaction.objectStore("media").get(photoId) as IDBRequest<StoredMedia | undefined>,
  );
  await transactionDone(transaction);
  if (!stored) throw new Error("Файл фото не найден в браузерном preview");
  return Uint8Array.from(stored.bytes);
}

function toBase64(bytes: Uint8Array): string {
  let binary = "";
  const chunkSize = 0x8000;
  for (let offset = 0; offset < bytes.length; offset += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(offset, offset + chunkSize));
  }
  return btoa(binary);
}

function fromBase64(value: string): Uint8Array {
  const binary = atob(value);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) bytes[index] = binary.charCodeAt(index);
  return bytes;
}

export async function getSnapshot(): Promise<CatalogSnapshot> {
  if (isDesktop) return invoke<CatalogSnapshot>("get_snapshot");
  return readPreviewSnapshot();
}

export async function addCollection(name: string, presetId: string): Promise<Collection> {
  if (isDesktop) {
    return invoke<Collection>("add_collection", { name, presetId });
  }
  const collection = { id: newId("collection"), name: collectionName(name), preset_id: presetId };
  await updatePreview((snapshot) => {
    if (!snapshot.metahub.presets.some((preset) => preset.id === presetId)) {
      throw new Error("Пресет коллекции отсутствует в активном метахабе");
    }
    snapshot.user_data.collections.push(collection);
    return snapshot;
  });
  return collection;
}

export async function renameCollection(collectionId: string, name: string): Promise<Collection> {
  if (isDesktop) return invoke<Collection>("rename_collection", { collectionId, name });
  let updated: Collection | undefined;
  await updatePreview((snapshot) => {
    const collection = snapshot.user_data.collections.find((item) => item.id === collectionId);
    if (!collection) throw new Error("Коллекция не найдена");
    collection.name = collectionName(name);
    updated = collection;
    return snapshot;
  });
  return updated!;
}

export async function deleteCollection(collectionId: string): Promise<void> {
  if (isDesktop) return invoke("delete_collection", { collectionId });
  await updatePreview((snapshot) => {
    if (snapshot.user_data.specimens.some((item) => item.collection_id === collectionId)) {
      throw new Error("Сначала удалите предметы из коллекции");
    }
    snapshot.user_data.collections = snapshot.user_data.collections.filter(
      (item) => item.id !== collectionId,
    );
    return snapshot;
  });
}

export async function storePhoto(file: File): Promise<PhotoRef> {
  if (!isDesktop) return previewStorePhoto(file);
  const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
  return invoke<PhotoRef>("store_photo", { name: file.name, mimeType: file.type, bytes });
}

export async function readPhoto(photoId: string): Promise<Uint8Array> {
  if (!isDesktop) return previewReadPhoto(photoId);
  return Uint8Array.from(await invoke<number[]>("read_photo", { photoId }));
}

export async function saveSpecimen(
  specimenId: string | null,
  collectionId: string,
  values: Specimen["values"],
  photos: PhotoRef[],
): Promise<Specimen> {
  if (isDesktop) {
    return invoke<Specimen>("save_specimen", { specimenId, collectionId, values, photos });
  }
  const id = specimenId ?? newId("specimen");
  const snapshot = await updatePreview((next) => {
    const collection = validateDraft(next, collectionId, values, photos);
    const specimen: Specimen = { id, collection_id: collection.id, preset_id: collection.preset_id, values, photos };
    const index = next.user_data.specimens.findIndex((item) => item.id === specimen.id);
    if (index >= 0) next.user_data.specimens[index] = specimen;
    else if (specimenId === null) next.user_data.specimens.push(specimen);
    else throw new Error("Предмет не найден");
    return next;
  });
  return snapshot.user_data.specimens.find((item) => item.id === id)!;
}

export async function deleteSpecimen(specimenId: string): Promise<void> {
  if (isDesktop) return invoke("delete_specimen", { specimenId });
  await updatePreview((snapshot) => {
    snapshot.user_data.specimens = snapshot.user_data.specimens.filter(
      (item) => item.id !== specimenId,
    );
    return snapshot;
  });
}

export async function createBackup(): Promise<BackupArtifact> {
  if (isDesktop) {
    const bytes = await invoke<number[]>("create_backup");
    return {
      bytes: Uint8Array.from(bytes),
      fileName: `universo-collections-backup-${new Date().toISOString().slice(0, 10)}.upbackup`,
      mimeType: "application/zip",
      previewOnly: false,
    };
  }
  const snapshot = await readPreviewSnapshot();
  const ids = new Set(snapshot.user_data.specimens.flatMap((item) => item.photos.map((photo) => photo.id)));
  const media: Array<{ id: string; bytes: string }> = [];
  for (const id of ids) media.push({ id, bytes: toBase64(await previewReadPhoto(id)) });
  const document = JSON.stringify({
    format: previewBackupFormat,
    schema_version: 1,
    snapshot,
    media,
  });
  return {
    bytes: new TextEncoder().encode(document),
    fileName: `collections-browser-preview-${new Date().toISOString().slice(0, 10)}.json`,
    mimeType: "application/json",
    previewOnly: true,
  };
}

export async function saveBackup(): Promise<string> {
  if (!isDesktop) {
    throw new Error("Сохранение в системную папку доступно только в desktop-приложении");
  }
  return invoke<string>("save_backup");
}

export async function restoreBackup(bytes: Uint8Array): Promise<CatalogSnapshot> {
  if (isDesktop) {
    return invoke<CatalogSnapshot>("restore_backup", bytes);
  }
  let parsed: {
    format?: string;
    schema_version?: number;
    snapshot?: CatalogSnapshot;
    media?: Array<{ id: string; bytes: string }>;
  };
  try {
    parsed = JSON.parse(new TextDecoder().decode(bytes)) as typeof parsed;
  } catch {
    throw new Error("Выбранный файл не является корректной резервной копией браузерного preview");
  }
  const current = freshSnapshot();
  if (
    parsed?.format !== previewBackupFormat ||
    parsed.schema_version !== 1 ||
    !parsed.snapshot ||
    parsed.snapshot.install_state?.active_application_id !==
      current.install_state.active_application_id ||
    parsed.snapshot.metahub?.metahub_id !== current.metahub.metahub_id ||
    parsed.snapshot.metahub.revision !== current.metahub.revision ||
    !Array.isArray(parsed.media)
  ) {
    throw new Error("Резервная копия preview несовместима с активным приложением");
  }
  const data = parsed.snapshot.user_data;
  const invalidCatalog = () => new Error("Резервная копия содержит некорректные данные каталога");
  if (data?.schema_version !== 1 || !Array.isArray(data.collections) || !Array.isArray(data.specimens)) {
    throw invalidCatalog();
  }
  const collections = new Set<string>();
  for (const item of data.collections) {
    if (typeof item?.id !== "string" || !item.id || collections.has(item.id)
      || typeof item.name !== "string" || collectionName(item.name) !== item.name
      || !current.metahub.presets.some((preset) => preset.id === item.preset_id)) {
      throw invalidCatalog();
    }
    collections.add(item.id);
  }
  current.user_data = data;
  const specimens = new Set<string>();
  for (const item of data.specimens) {
    if (typeof item?.id !== "string" || !item.id || specimens.has(item.id)
      || !item.values || typeof item.values !== "object" || Array.isArray(item.values)
      || !Array.isArray(item.photos) || item.photos.some((photo) => (
        typeof photo?.id !== "string" || !/^[a-f0-9]{64}$/.test(photo.id)
        || typeof photo.name !== "string" || !photo.name
        || !["image/jpeg", "image/png", "image/webp", "image/gif"].includes(photo.mime_type)
      ))) {
      throw invalidCatalog();
    }
    const collection = validateDraft(current, item.collection_id, item.values, item.photos);
    if (collection.preset_id !== item.preset_id) throw invalidCatalog();
    specimens.add(item.id);
  }
  if (parsed.media.some((item) => typeof item?.id !== "string" || typeof item.bytes !== "string")) {
    throw invalidCatalog();
  }
  const expectedPhotoIds = new Set(
    parsed.snapshot.user_data.specimens.flatMap((item) => item.photos.map((photo) => photo.id)),
  );
  const mediaIds = new Set(parsed.media.map((item) => item.id));
  if (expectedPhotoIds.size !== parsed.media.length || expectedPhotoIds.size !== mediaIds.size
    || [...expectedPhotoIds].some((id) => !mediaIds.has(id))) {
    throw new Error("Резервная копия не содержит все фото записей");
  }
  const decoded = parsed.media.map((item) => ({ id: item.id, bytes: fromBase64(item.bytes) }));
  for (const media of decoded) {
    if (!media.bytes.length || media.bytes.length > 25 * 1024 * 1024) throw invalidCatalog();
    const hash = new Uint8Array(
      await crypto.subtle.digest("SHA-256", media.bytes.slice().buffer as ArrayBuffer),
    );
    const actual = Array.from(hash, (byte) => byte.toString(16).padStart(2, "0")).join("");
    if (actual !== media.id) throw new Error("Контрольная сумма фото не совпала");
  }
  const database = await openDatabase();
  const transaction = database.transaction(["media", "state"], "readwrite");
  const mediaStore = transaction.objectStore("media");
  for (const media of decoded) mediaStore.put({ id: media.id, bytes: Array.from(media.bytes) });
  transaction.objectStore("state").put({ key: stateKey, snapshot: current });
  await transactionDone(transaction);
  return current;
}

export async function installPackage(bytes: Uint8Array): Promise<string> {
  if (!isDesktop) {
    throw new Error("Установка ZIP-пакетов доступна в desktop-приложении; браузерный preview её не проверяет");
  }
  return invoke<string>("install_package", { bytes: Array.from(bytes) });
}

export function isDesktopRuntime(): boolean {
  return isDesktop;
}

export function fieldLabel(field: MetahubField, locale = metahub.default_locale): string {
  return field.labels[locale] ?? field.labels.en ?? field.id;
}

export function presetLabel(preset: MetahubPreset, locale = metahub.default_locale): string {
  return preset.labels[locale] ?? preset.labels.en ?? preset.id;
}

export function normalizedSearchText(value: string): string {
  return normalizeText(value);
}
