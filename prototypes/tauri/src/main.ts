import "./app.css";
import {
  addCollection,
  createBackup,
  deleteCollection,
  deleteSpecimen,
  fieldLabel,
  getSnapshot,
  installPackage,
  isDesktopRuntime,
  normalizedSearchText,
  presetLabel,
  readPhoto,
  renameCollection,
  restoreBackup,
  saveBackup,
  saveSpecimen,
  storePhoto,
  type CatalogSnapshot,
  type Collection,
  type MetahubField,
  type MetahubPreset,
  type PhotoRef,
  type Specimen,
} from "./api";

const app = document.querySelector<HTMLDivElement>("#app");
if (!app) throw new Error("Missing app root");

app.innerHTML = `
  <div class="app-shell">
    <header class="topbar">
      <a class="brand" href="#" aria-label="Universo Platformo — главная">
        <span class="brand-mark" aria-hidden="true">U</span>
        <span>Universo Platformo</span>
      </a>
      <span class="environment-tag" id="environment-tag"></span>
    </header>
    <div class="workspace">
      <aside class="sidebar" aria-label="Коллекции">
        <div class="sidebar-heading">
          <p class="eyebrow">Ваш каталог</p>
          <button class="icon-button" id="add-collection" type="button" aria-label="Создать коллекцию" title="Создать коллекцию">+</button>
        </div>
        <nav id="collection-nav" aria-label="Список коллекций"></nav>
        <p class="sidebar-note">Предметы хранятся локально. Фото копируются в управляемое приложением хранилище.</p>
      </aside>
      <main>
        <div class="page-heading">
          <div>
            <p class="eyebrow">Локальный каталог</p>
            <h1>Управление коллекциями</h1>
            <p class="subtitle" id="page-subtitle">Монеты, боны и марки — в одном каталоге</p>
          </div>
          <div class="heading-actions">
            <button id="restore-button" type="button">Восстановить копию</button>
            <button id="backup-button" type="button">Создать резервную копию</button>
            <button class="primary" id="add-specimen" type="button">Добавить предмет</button>
          </div>
        </div>
        <section class="card" aria-label="Каталог предметов">
          <div class="toolbar">
            <div class="field search">
              <label for="search">Поиск по текстовым полям</label>
              <input id="search" type="search" placeholder="Название или заметки" autocomplete="off" />
            </div>
            <div class="field filter-field">
              <label for="preset-filter">Тип предмета</label>
              <select id="preset-filter"><option value="all">Все типы</option></select>
            </div>
            <button id="rename-collection" type="button" hidden>Переименовать коллекцию</button>
            <button class="danger-quiet" id="delete-collection" type="button" hidden>Удалить пустую коллекцию</button>
          </div>
          <div class="table-wrap">
            <table>
              <caption class="assistive-only">Предметы выбранной коллекции</caption>
              <thead><tr id="table-head"></tr></thead>
              <tbody id="record-rows"></tbody>
            </table>
            <section class="empty-state" id="empty-state" hidden>
              <div class="empty-mark" aria-hidden="true">◇</div>
              <h2 id="empty-title">Пока здесь нет предметов</h2>
              <p id="empty-description">Добавьте первый экземпляр или измените условия поиска.</p>
              <button class="primary" id="empty-add" type="button">Добавить предмет</button>
            </section>
          </div>
          <footer class="list-footer">
            <span id="result-count" aria-live="polite"></span>
            <button id="show-more" type="button" hidden>Показать ещё</button>
            <span id="save-status" role="status">Изменения сохраняются локально</span>
          </footer>
        </section>
        <p class="global-error" id="global-error" role="alert" hidden></p>
      </main>
    </div>
  </div>
  <dialog class="form-dialog" id="collection-dialog" aria-labelledby="collection-dialog-title">
    <form class="form-content" id="collection-form">
      <div class="dialog-heading">
        <div><p class="eyebrow">Новая группа предметов</p><h2 id="collection-dialog-title">Создать коллекцию</h2></div>
        <button class="icon-button" id="close-collection-dialog" type="button" aria-label="Закрыть">×</button>
      </div>
      <div class="field"><label for="collection-name">Название коллекции</label><input id="collection-name" name="name" maxlength="128" required autocomplete="off" /></div>
      <div class="field"><label for="collection-preset">Тип предметов</label><select id="collection-preset" name="presetId" required></select></div>
      <p class="form-error" id="collection-error" role="alert" hidden></p>
      <div class="form-actions"><button id="cancel-collection" type="button">Отмена</button><button class="primary" type="submit">Создать коллекцию</button></div>
    </form>
  </dialog>
  <dialog class="form-dialog specimen-dialog" id="specimen-dialog" aria-labelledby="specimen-dialog-title">
    <form class="form-content" id="specimen-form">
      <div class="dialog-heading">
        <div><p class="eyebrow" id="specimen-preset-label"></p><h2 id="specimen-dialog-title">Новый предмет</h2></div>
        <button class="icon-button" id="close-specimen-dialog" type="button" aria-label="Закрыть">×</button>
      </div>
      <div class="field"><label for="specimen-collection">Коллекция</label><select id="specimen-collection" name="collectionId" required></select></div>
      <div class="dynamic-fields" id="dynamic-fields"></div>
      <p class="form-error" id="specimen-error" role="alert" hidden></p>
      <div class="form-actions"><button id="cancel-specimen" type="button">Отмена</button><button class="primary" type="submit">Сохранить предмет</button></div>
    </form>
  </dialog>
  <dialog class="photo-viewer" id="photo-viewer" aria-labelledby="photo-viewer-title">
    <div class="photo-viewer-content">
      <div class="dialog-heading">
        <div><p class="eyebrow">Фотография предмета</p><h2 id="photo-viewer-title">Просмотр фотографии</h2></div>
        <button class="icon-button" id="close-photo-viewer" type="button" aria-label="Закрыть просмотр">×</button>
      </div>
      <img class="photo-viewer-image" id="photo-viewer-image" alt="" hidden />
      <p class="photo-viewer-status" id="photo-viewer-status" role="status"></p>
    </div>
  </dialog>
  <input id="restore-file" type="file" accept=".upbackup,.json,application/zip,application/json" hidden />
  <input id="package-file" type="file" accept=".upkg,.zip,application/zip" hidden />
  <div class="toast-region" id="toast-region" aria-live="polite" aria-atomic="true"></div>
`;

const collectionNav = app.querySelector<HTMLElement>("#collection-nav")!;
const presetFilter = app.querySelector<HTMLSelectElement>("#preset-filter")!;
const searchInput = app.querySelector<HTMLInputElement>("#search")!;
const tableHead = app.querySelector<HTMLTableRowElement>("#table-head")!;
const recordRows = app.querySelector<HTMLTableSectionElement>("#record-rows")!;
const emptyState = app.querySelector<HTMLElement>("#empty-state")!;
const emptyTitle = app.querySelector<HTMLHeadingElement>("#empty-title")!;
const emptyDescription = app.querySelector<HTMLParagraphElement>("#empty-description")!;
const resultCount = app.querySelector<HTMLSpanElement>("#result-count")!;
const showMore = app.querySelector<HTMLButtonElement>("#show-more")!;
const saveStatus = app.querySelector<HTMLSpanElement>("#save-status")!;
const globalError = app.querySelector<HTMLParagraphElement>("#global-error")!;
const collectionDialog = app.querySelector<HTMLDialogElement>("#collection-dialog")!;
const collectionForm = app.querySelector<HTMLFormElement>("#collection-form")!;
const collectionName = app.querySelector<HTMLInputElement>("#collection-name")!;
const collectionPreset = app.querySelector<HTMLSelectElement>("#collection-preset")!;
const collectionError = app.querySelector<HTMLParagraphElement>("#collection-error")!;
const specimenDialog = app.querySelector<HTMLDialogElement>("#specimen-dialog")!;
const specimenForm = app.querySelector<HTMLFormElement>("#specimen-form")!;
const specimenCollection = app.querySelector<HTMLSelectElement>("#specimen-collection")!;
const dynamicFields = app.querySelector<HTMLDivElement>("#dynamic-fields")!;
const specimenTitle = app.querySelector<HTMLHeadingElement>("#specimen-dialog-title")!;
const specimenPresetLabel = app.querySelector<HTMLParagraphElement>("#specimen-preset-label")!;
const specimenError = app.querySelector<HTMLParagraphElement>("#specimen-error")!;
const photoViewer = app.querySelector<HTMLDialogElement>("#photo-viewer")!;
const photoViewerImage = app.querySelector<HTMLImageElement>("#photo-viewer-image")!;
const photoViewerStatus = app.querySelector<HTMLParagraphElement>("#photo-viewer-status")!;
const restoreFile = app.querySelector<HTMLInputElement>("#restore-file")!;
const packageFile = app.querySelector<HTMLInputElement>("#package-file")!;
const toastRegion = app.querySelector<HTMLDivElement>("#toast-region")!;
const previewObjectUrls: string[] = [];
let photoViewerObjectUrl: string | null = null;
let photoViewerRequest = 0;

let snapshot: CatalogSnapshot;
let selectedCollectionId: string | null = null;
let selectedPresetId = "all";
let editingSpecimen: Specimen | null = null;
let savingSpecimen = false;
let visibleLimit = 250;
let existingPhotos: PhotoRef[] = [];

function makeElement<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className?: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (text !== undefined) element.textContent = text;
  return element;
}

function setError(element: HTMLElement, message: string): void {
  element.textContent = message;
  element.hidden = !message;
}

function showToast(message: string): void {
  toastRegion.textContent = message;
  toastRegion.classList.add("visible");
  window.setTimeout(() => toastRegion.classList.remove("visible"), 3200);
}

function setBusy(busy: boolean, message = "Изменения сохраняются локально"): void {
  saveStatus.textContent = busy ? message : "Изменения сохраняются локально";
  app!.setAttribute("aria-busy", String(busy));
}

function presetForCollection(collectionId: string): MetahubPreset | undefined {
  const collection = snapshot.user_data.collections.find((item) => item.id === collectionId);
  return snapshot.metahub.presets.find((preset) => preset.id === collection?.preset_id);
}

function currentCollection(): Collection | undefined {
  return snapshot.user_data.collections.find((item) => item.id === selectedCollectionId);
}

function visibleSpecimens(): Specimen[] {
  const query = normalizedSearchText(searchInput.value.trim());
  return snapshot.user_data.specimens.filter((specimen) => {
    const collection = snapshot.user_data.collections.find(
      (item) => item.id === specimen.collection_id,
    );
    if (!collection) return false;
    if (selectedCollectionId && specimen.collection_id !== selectedCollectionId) return false;
    if (selectedPresetId !== "all" && specimen.preset_id !== selectedPresetId) return false;
    if (!query) return true;
    const preset = snapshot.metahub.presets.find((item) => item.id === specimen.preset_id);
    if (!preset) return false;
    const searchable = preset.fields
      .filter((field) => field.searchable)
      .map((field) => specimen.values[field.id])
      .filter((value) => value !== null && value !== undefined)
      .map((value) => String(value))
      .join(" ");
    return normalizedSearchText(searchable).includes(query);
  });
}

function renderCollectionNav(): void {
  collectionNav.replaceChildren();
  const allButton = makeElement("button", "collection-nav-item");
  allButton.type = "button";
  allButton.setAttribute("aria-current", selectedCollectionId === null ? "page" : "false");
  const allIcon = makeElement("span", "collection-icon", "◫");
  allIcon.setAttribute("aria-hidden", "true");
  const allText = makeElement("span", "collection-nav-copy");
  allText.append(makeElement("span", "collection-nav-name", "Все предметы"));
  allText.append(makeElement("span", "collection-nav-count", String(snapshot.user_data.specimens.length)));
  allButton.append(allIcon, allText);
  allButton.addEventListener("click", () => {
    selectedCollectionId = null;
    render();
  });
  collectionNav.append(allButton);

  for (const collection of snapshot.user_data.collections) {
    const button = makeElement("button", "collection-nav-item");
    button.type = "button";
    button.setAttribute("aria-current", selectedCollectionId === collection.id ? "page" : "false");
    const icon = makeElement("span", "collection-icon", "◇");
    icon.setAttribute("aria-hidden", "true");
    const copy = makeElement("span", "collection-nav-copy");
    const preset = snapshot.metahub.presets.find((item) => item.id === collection.preset_id);
    copy.append(makeElement("span", "collection-nav-name", collection.name));
    copy.append(
      makeElement(
        "span",
        "collection-nav-count",
         `${preset ? presetLabel(preset, snapshot.metahub.default_locale) : collection.preset_id} · ${
          snapshot.user_data.specimens.filter((item) => item.collection_id === collection.id).length
        }`,
      ),
    );
    button.append(icon, copy);
    button.addEventListener("click", () => {
      selectedCollectionId = collection.id;
      selectedPresetId = "all";
      presetFilter.value = "all";
      render();
    });
    collectionNav.append(button);
  }
}

function renderPresetFilters(): void {
  presetFilter.replaceChildren(new Option("Все типы", "all"));
  for (const preset of snapshot.metahub.presets) {
    presetFilter.add(new Option(presetLabel(preset, snapshot.metahub.default_locale), preset.id));
  }
  presetFilter.value = selectedPresetId;
  collectionPreset.replaceChildren();
  for (const preset of snapshot.metahub.presets) {
    collectionPreset.add(new Option(presetLabel(preset, snapshot.metahub.default_locale), preset.id));
  }
}

function displayValue(value: unknown): string {
  if (typeof value === "boolean") return value ? "Да" : "Нет";
  if (value === null || value === undefined || value === "") return "—";
  return String(value);
}

function listFields(presets: MetahubPreset[]): MetahubField[] {
  const first = presets[0];
  if (!first) return [];
  return first.fields.filter(
    (field) =>
      field.id !== "name" &&
      field.type !== "images" &&
      presets.every((preset) =>
        preset.fields.some((candidate) => candidate.id === field.id && candidate.type === field.type),
      ),
  );
}

function releaseObjectUrls(): void {
  for (const url of previewObjectUrls.splice(0)) URL.revokeObjectURL(url);
}

function renderTable(): void {
  releaseObjectUrls();
  tableHead.replaceChildren();
  recordRows.replaceChildren();
  const matching = visibleSpecimens();
  const relevantPresets = selectedCollectionId
    ? [presetForCollection(selectedCollectionId)].filter(
        (preset): preset is MetahubPreset => Boolean(preset),
      )
    : selectedPresetId !== "all"
      ? snapshot.metahub.presets.filter((preset) => preset.id === selectedPresetId)
      : snapshot.metahub.presets;
  const fields = listFields(relevantPresets);
  const headings = [
    "Название",
    "Тип",
    "Коллекция",
    ...fields.map((field) => fieldLabel(field, snapshot.metahub.default_locale)),
    "Фото",
    "Действия",
  ];
  for (const heading of headings) tableHead.append(makeElement("th", "", heading));
  const limited = matching.slice(0, visibleLimit);
  for (const specimen of limited) {
    const collection = snapshot.user_data.collections.find(
      (item) => item.id === specimen.collection_id,
    );
    const preset = snapshot.metahub.presets.find((item) => item.id === specimen.preset_id);
    const row = makeElement("tr");
    const nameCell = makeElement("td", "record-name-cell");
    const openButton = makeElement("button", "link-button", displayValue(specimen.values.name));
    openButton.type = "button";
    openButton.setAttribute("aria-label", `Открыть предмет: ${displayValue(specimen.values.name)}`);
    openButton.addEventListener("click", () => openSpecimenEditor(specimen));
    nameCell.append(openButton);
    row.append(nameCell);

    const kind = makeElement("td");
    kind.append(
      makeElement(
        "span",
        "kind-chip",
        preset ? presetLabel(preset, snapshot.metahub.default_locale) : specimen.preset_id,
      ),
    );
    row.append(kind);
    row.append(makeElement("td", "", collection?.name ?? "Коллекция удалена"));
    for (const field of fields) {
      const cell = makeElement("td", field.type === "multiline" ? "multiline-cell" : "");
      cell.textContent = displayValue(specimen.values[field.id]);
      if (field.type === "multiline" && cell.textContent !== "—") cell.title = cell.textContent;
      row.append(cell);
    }
    row.append(makeElement("td", "", specimen.photos.length ? `${specimen.photos.length} фото` : "—"));

    const actions = makeElement("td", "row-actions");
    const edit = makeElement("button", "small-button", "Изменить");
    edit.type = "button";
    edit.setAttribute("aria-label", `Изменить предмет: ${displayValue(specimen.values.name)}`);
    edit.addEventListener("click", () => openSpecimenEditor(specimen));
    const remove = makeElement("button", "small-button danger-quiet", "Удалить");
    remove.type = "button";
    remove.setAttribute("aria-label", `Удалить предмет: ${displayValue(specimen.values.name)}`);
    remove.addEventListener("click", () => void removeSpecimen(specimen));
    actions.append(edit, remove);
    row.append(actions);
    recordRows.append(row);
  }

  const selected = currentCollection();
  const isEmptyCatalog = snapshot.user_data.collections.length === 0;
  const hasSearch = Boolean(searchInput.value.trim()) || selectedPresetId !== "all";
  emptyState.hidden = matching.length > 0;
  if (isEmptyCatalog) {
    emptyTitle.textContent = "Создайте первую коллекцию";
    emptyDescription.textContent = "Выберите тип предметов — монеты, боны или марки.";
    app!.querySelector<HTMLButtonElement>("#empty-add")!.textContent = "Создать коллекцию";
  } else if (hasSearch) {
    emptyTitle.textContent = "Ничего не найдено";
    emptyDescription.textContent = "Измените поисковый запрос или фильтр.";
    app!.querySelector<HTMLButtonElement>("#empty-add")!.textContent = "Сбросить фильтры";
  } else {
    emptyTitle.textContent = selected ? `Коллекция «${selected.name}» пока пуста` : "Пока нет предметов";
    emptyDescription.textContent = "Добавьте первый физический экземпляр в каталог.";
    app!.querySelector<HTMLButtonElement>("#empty-add")!.textContent = "Добавить предмет";
  }
  const addSpecimen = app!.querySelector<HTMLButtonElement>("#add-specimen")!;
  addSpecimen.disabled = isEmptyCatalog;
  addSpecimen.classList.toggle("primary", matching.length > 0 || hasSearch);
  app!.querySelector<HTMLButtonElement>("#rename-collection")!.hidden = !selected;
  app!.querySelector<HTMLButtonElement>("#delete-collection")!.hidden = !selected;
  app!.querySelector<HTMLButtonElement>("#delete-collection")!.disabled =
    Boolean(selected && snapshot.user_data.specimens.some((item) => item.collection_id === selected.id));
  resultCount.textContent = `${matching.length.toLocaleString("ru-RU")} из ${snapshot.user_data.specimens.length.toLocaleString("ru-RU")} предметов`;
  showMore.hidden = limited.length === matching.length;
  app!.querySelector<HTMLParagraphElement>("#page-subtitle")!.textContent = selected
    ? `${selected.name} · ${presetForCollection(selected.id) ? presetLabel(presetForCollection(selected.id)!, snapshot.metahub.default_locale) : ""}`
    : "Монеты, боны и марки — в одном каталоге";
}

function render(): void {
  visibleLimit = 250;
  setError(globalError, "");
  renderCollectionNav();
  renderPresetFilters();
  renderTable();
}

function closeDialog(dialog: HTMLDialogElement, form: HTMLFormElement): void {
  dialog.close();
  form.reset();
}

function openCollectionDialog(): void {
  collectionForm.reset();
  setError(collectionError, "");
  collectionDialog.showModal();
  collectionName.focus();
}

function getCollectionForSpecimen(specimen: Specimen | null): Collection | undefined {
  return specimen
    ? snapshot.user_data.collections.find((item) => item.id === specimen.collection_id)
    : currentCollection() ?? snapshot.user_data.collections[0];
}

function buildFieldControl(field: MetahubField, value: unknown): HTMLElement {
  const wrapper = makeElement("div", `field field-${field.type}`);
  const id = `specimen-field-${field.id}`;
  if (field.type === "boolean") {
    const label = makeElement("label", "checkbox-label");
    const input = makeElement("input");
    input.type = "checkbox";
    input.id = id;
    input.dataset.fieldId = field.id;
    input.checked = value === true;
    label.append(input, document.createTextNode(fieldLabel(field, snapshot.metahub.default_locale)));
    wrapper.append(label);
    return wrapper;
  }
  const label = makeElement("label", "", fieldLabel(field, snapshot.metahub.default_locale));
  label.htmlFor = id;
  const input =
    field.type === "multiline"
      ? makeElement("textarea")
      : makeElement("input");
  input.id = id;
  input.dataset.fieldId = field.id;
  input.required = field.required;
  if (input instanceof HTMLInputElement) {
    input.type =
      field.type === "integer" || field.type === "decimal"
        ? "number"
        : field.type === "date"
          ? "date"
          : "text";
    if (field.type === "integer") input.step = "1";
    if (field.type === "decimal") input.step = "any";
    if (field.id === "name") input.maxLength = 256;
    if (field.id === "year" && field.type === "integer") {
      input.min = "1";
      input.max = "2099";
    }
  }
  if (input instanceof HTMLTextAreaElement) input.maxLength = 16_384;
  if (typeof value === "string" || typeof value === "number") input.value = String(value);
  wrapper.append(label, input);
  return wrapper;
}

function renderPhotoControls(field: MetahubField, photos: PhotoRef[]): HTMLElement {
  const wrapper = makeElement("div", "field photo-field");
  const label = makeElement("label", "", fieldLabel(field, snapshot.metahub.default_locale));
  label.htmlFor = "new-photos";
  const input = makeElement("input");
  input.type = "file";
  input.id = "new-photos";
  input.accept = "image/jpeg,image/png,image/webp,image/gif";
  input.multiple = true;
  input.dataset.photoInput = "true";
  const current = makeElement("div", "existing-photos");
  for (const photo of photos) {
    const line = makeElement("div", "existing-photo");
    const preview = makeElement("button", "photo-preview-button");
    preview.type = "button";
    preview.dataset.photoId = photo.id;
    preview.setAttribute("aria-label", `Открыть фотографию: ${photo.name}`);
    preview.title = "Открыть фотографию в полном размере";
    const image = makeElement("img");
    image.alt = "";
    image.setAttribute("aria-hidden", "true");
    preview.append(image, makeElement("span", "photo-name", photo.name));

    const remove = makeElement("button", "photo-remove-button", "Удалить");
    remove.type = "button";
    remove.dataset.removePhotoId = photo.id;
    remove.setAttribute("aria-pressed", "false");
    remove.setAttribute("aria-label", `Удалить фото ${photo.name} при сохранении`);
    remove.addEventListener("click", () => {
      const marked = remove.getAttribute("aria-pressed") !== "true";
      remove.setAttribute("aria-pressed", String(marked));
      remove.textContent = marked ? "Восстановить" : "Удалить";
      remove.setAttribute(
        "aria-label",
        marked
          ? `Восстановить фото ${photo.name}`
          : `Удалить фото ${photo.name} при сохранении`,
      );
      line.classList.toggle("marked-for-removal", marked);
    });
    preview.addEventListener("click", () => void openPhotoViewer(photo));
    line.append(preview, remove);
    current.append(line);
  }
  const help = makeElement(
    "p",
    "field-help",
    "Нажмите на миниатюру, чтобы открыть фото. «Удалить» помечает его на удаление при сохранении; «Восстановить» отменяет пометку. JPEG, PNG, WebP и GIF, до 25 МиБ на файл.",
  );
  wrapper.append(label, input, current, help);
  return wrapper;
}

function openSpecimenEditor(specimen: Specimen | null = null): void {
  if (!snapshot.user_data.collections.length) {
    openCollectionDialog();
    return;
  }
  editingSpecimen = specimen;
  const collection = getCollectionForSpecimen(specimen);
  if (!collection) return;
  existingPhotos = specimen ? [...specimen.photos] : [];
  specimenTitle.textContent = specimen ? "Изменить предмет" : "Новый предмет";
  specimenPresetLabel.textContent =
    presetForCollection(collection.id)
      ? presetLabel(presetForCollection(collection.id)!, snapshot.metahub.default_locale)
      : "";
  specimenCollection.replaceChildren();
  for (const item of snapshot.user_data.collections) {
    const option = new Option(item.name, item.id);
    option.selected = item.id === collection.id;
    specimenCollection.add(option);
  }
  if (specimen) specimenCollection.disabled = true;
  else specimenCollection.disabled = false;
  const preset = presetForCollection(collection.id);
  dynamicFields.replaceChildren();
  if (preset) {
    for (const field of preset.fields) {
      if (field.type === "images") {
        dynamicFields.append(renderPhotoControls(field, existingPhotos));
      } else {
        dynamicFields.append(buildFieldControl(field, specimen?.values[field.id]));
      }
    }
  }
  setError(specimenError, "");
  specimenDialog.showModal();
  renderPhotoPreviews();
  specimenDialog.querySelector<HTMLInputElement>("input:not([type=checkbox])")?.focus();
}

function readFormValues(preset: MetahubPreset): Specimen["values"] {
  const values: Specimen["values"] = {};
  for (const field of preset.fields) {
    if (field.type === "images") continue;
    const input = dynamicFields.querySelector<HTMLInputElement | HTMLTextAreaElement>(
      `[data-field-id="${field.id}"]`,
    );
    if (!input) continue;
    if (field.type === "boolean" && input instanceof HTMLInputElement) {
      values[field.id] = input.checked;
    } else if (!input.value.trim()) {
      if (field.required) input.reportValidity();
      continue;
    } else if (field.type === "integer") {
      const value = Number(input.value);
      if (!Number.isSafeInteger(value)) throw new Error(`Введите целое число: «${fieldLabel(field)}»`);
      values[field.id] = value;
    } else if (field.type === "decimal") {
      values[field.id] = Number(input.value);
    } else {
      values[field.id] = input.value.trim();
    }
  }
  return values;
}

async function submitSpecimen(event: SubmitEvent): Promise<void> {
  event.preventDefault();
  if (savingSpecimen) return;
  setError(specimenError, "");
  const collectionId = specimenCollection.value;
  const collection = snapshot.user_data.collections.find((item) => item.id === collectionId);
  const preset = collection
    ? snapshot.metahub.presets.find((item) => item.id === collection.preset_id)
    : undefined;
  if (!collection || !preset) {
    setError(specimenError, "Выберите коллекцию с доступным пресетом.");
    return;
  }
  if (!specimenForm.reportValidity()) return;

  const specimenId = editingSpecimen?.id ?? null;
  savingSpecimen = true;
  const controls = Array.from(specimenDialog.querySelectorAll<HTMLButtonElement>("button:not(:disabled)"));
  controls.forEach((button) => { button.disabled = true; });
  setBusy(true, "Сохраняю предмет и фотографии…");
  try {
    const values = readFormValues(preset);
    const removals = new Set(
      Array.from(
        dynamicFields.querySelectorAll<HTMLButtonElement>(
          "[data-remove-photo-id][aria-pressed=\"true\"]",
        ),
      )
        .map((input) => input.dataset.removePhotoId!)
        .filter(Boolean),
    );
    const photos = existingPhotos.filter((photo) => !removals.has(photo.id));
    const photoInput = dynamicFields.querySelector<HTMLInputElement>("[data-photo-input]");
    for (const file of Array.from(photoInput?.files ?? [])) photos.push(await storePhoto(file));
    await saveSpecimen(specimenId, collectionId, values, photos);
    snapshot = await getSnapshot();
    closeDialog(specimenDialog, specimenForm);
    editingSpecimen = null;
    existingPhotos = [];
    render();
    showToast("Предмет сохранён");
  } catch (error) {
    setError(specimenError, error instanceof Error ? error.message : String(error));
  } finally {
    savingSpecimen = false;
    controls.forEach((button) => { button.disabled = false; });
    setBusy(false);
  }
}

async function removeSpecimen(specimen: Specimen): Promise<void> {
  if (!window.confirm(`Удалить «${displayValue(specimen.values.name)}»? Это действие нельзя отменить.`)) {
    return;
  }
  setBusy(true, "Удаляю предмет…");
  try {
    await deleteSpecimen(specimen.id);
    snapshot = await getSnapshot();
    render();
    showToast("Предмет удалён");
  } catch (error) {
    setError(globalError, error instanceof Error ? error.message : String(error));
  } finally {
    setBusy(false);
  }
}

async function submitCollection(event: SubmitEvent): Promise<void> {
  event.preventDefault();
  setError(collectionError, "");
  if (!collectionForm.reportValidity()) return;
  setBusy(true, "Создаю коллекцию…");
  try {
    const collection = await addCollection(collectionName.value, collectionPreset.value);
    snapshot = await getSnapshot();
    selectedCollectionId = collection.id;
    selectedPresetId = "all";
    collectionDialog.close();
    render();
    showToast("Коллекция создана");
  } catch (error) {
    setError(collectionError, error instanceof Error ? error.message : String(error));
  } finally {
    setBusy(false);
  }
}

async function renameCurrentCollection(): Promise<void> {
  const collection = currentCollection();
  if (!collection) return;
  const name = window.prompt("Название коллекции", collection.name);
  if (name === null) return;
  try {
    await renameCollection(collection.id, name);
    snapshot = await getSnapshot();
    render();
  } catch (error) {
    setError(globalError, error instanceof Error ? error.message : String(error));
  }
}

async function removeCurrentCollection(): Promise<void> {
  const collection = currentCollection();
  if (!collection || snapshot.user_data.specimens.some((item) => item.collection_id === collection.id)) {
    return;
  }
  if (!window.confirm(`Удалить пустую коллекцию «${collection.name}»?`)) return;
  try {
    await deleteCollection(collection.id);
    snapshot = await getSnapshot();
    selectedCollectionId = null;
    render();
  } catch (error) {
    setError(globalError, error instanceof Error ? error.message : String(error));
  }
}

function downloadArtifact(bytes: Uint8Array, fileName: string, mimeType: string): void {
  const buffer = bytes.slice().buffer as ArrayBuffer;
  const url = URL.createObjectURL(new Blob([buffer], { type: mimeType }));
  const anchor = makeElement("a");
  anchor.href = url;
  anchor.download = fileName;
  document.body.append(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

async function exportBackup(): Promise<void> {
  setBusy(true, "Создаю проверенную резервную копию…");
  try {
    if (isDesktopRuntime()) {
      const fileName = await saveBackup();
      showToast(`Резервная копия сохранена в папку «Загрузки»: ${fileName}`);
      return;
    }
    const artifact = await createBackup();
    downloadArtifact(artifact.bytes, artifact.fileName, artifact.mimeType);
    showToast(
      artifact.previewOnly
        ? "Preview JSON сохранён. Desktop использует отдельный проверяемый ZIP-формат."
        : "Резервная копия ZIP сохранена",
    );
  } catch (error) {
    setError(globalError, error instanceof Error ? error.message : String(error));
  } finally {
    setBusy(false);
  }
}

async function importBackup(file: File): Promise<void> {
  restoreFile.value = "";
  const replacement = isDesktopRuntime() ? "каталог и активную ревизию метахаба" : "каталог";
  if (!window.confirm(`Восстановление заменит текущий ${replacement}. Продолжить?`)) return;
  setBusy(true, "Проверяю резервную копию…");
  try {
    snapshot = await restoreBackup(new Uint8Array(await file.arrayBuffer()));
    selectedCollectionId = null;
    selectedPresetId = "all";
    render();
    showToast("Резервная копия проверена и восстановлена");
  } catch (error) {
    setError(globalError, error instanceof Error ? error.message : String(error));
  } finally {
    setBusy(false);
  }
}

async function importPackage(file: File): Promise<void> {
  setBusy(true, "Проверяю декларативный пакет…");
  try {
    const outcome = await installPackage(new Uint8Array(await file.arrayBuffer()));
    snapshot = await getSnapshot();
    render();
    showToast(
      outcome === "already_installed"
        ? "Эта ревизия уже установлена"
        : outcome === "metahub_registered"
          ? "Ревизия метахаба зарегистрирована"
          : "Пакет установлен, активная форма обновлена",
    );
  } catch (error) {
    const detail = error instanceof Error ? error.message : String(error);
    if (detail.startsWith("package was rejected:")) {
      setError(
        globalError,
        `Пакет отклонён проверкой. Выберите корректный совместимый файл .upkg. Данные каталога не изменены. Подробности: ${detail.slice("package was rejected:".length).trim()}`,
      );
    } else if (detail.startsWith("conflict:")) {
      setError(
        globalError,
        `Конфликт идентификатора или ревизии пакета. Выберите другой пакет; данные каталога не изменены. Подробности: ${detail.slice("conflict:".length).trim()}`,
      );
    } else {
      setError(globalError, `Не удалось установить пакет. Данные каталога не изменены. Подробности: ${detail}`);
    }
  } finally {
    setBusy(false);
    packageFile.value = "";
  }
}

function renderPhotoPreviews(): void {
  const previews = dynamicFields.querySelectorAll<HTMLButtonElement>(".photo-preview-button");
  for (const preview of previews) {
    const photo = existingPhotos.find((item) => item.id === preview.dataset.photoId);
    const image = preview.querySelector<HTMLImageElement>("img");
    if (!photo || !image || image.src) continue;
    void readPhoto(photo.id)
      .then((bytes) => {
        if (!preview.isConnected) return;
        const url = URL.createObjectURL(new Blob([bytes.slice().buffer as ArrayBuffer], { type: photo.mime_type }));
        previewObjectUrls.push(url);
        image.src = url;
      })
      .catch(() => {
        if (preview.isConnected) preview.title = `Не удалось загрузить «${photo.name}»`;
      });
  }
}

async function openPhotoViewer(photo: PhotoRef): Promise<void> {
  const request = ++photoViewerRequest;
  photoViewerStatus.textContent = `Загружаю «${photo.name}»…`;
  photoViewerImage.hidden = true;
  photoViewer.showModal();
  try {
    const bytes = await readPhoto(photo.id);
    if (request !== photoViewerRequest || !photoViewer.open) return;
    photoViewerObjectUrl = URL.createObjectURL(
      new Blob([bytes.slice().buffer as ArrayBuffer], { type: photo.mime_type }),
    );
    photoViewerImage.src = photoViewerObjectUrl;
    photoViewerImage.alt = `Фотография предмета: ${photo.name}`;
    photoViewerImage.hidden = false;
    photoViewerStatus.textContent = photo.name;
  } catch (error) {
    if (request === photoViewerRequest && photoViewer.open) {
      photoViewerStatus.textContent =
        error instanceof Error ? `Не удалось открыть фото: ${error.message}` : "Не удалось открыть фото";
    }
  }
}

function setupEvents(): void {
  app!.querySelector<HTMLButtonElement>("#add-collection")!.addEventListener("click", openCollectionDialog);
  app!.querySelector<HTMLButtonElement>("#add-specimen")!.addEventListener("click", () => openSpecimenEditor());
  app!.querySelector<HTMLButtonElement>("#empty-add")!.addEventListener("click", () => {
    if (!snapshot.user_data.collections.length) openCollectionDialog();
    else if (searchInput.value.trim() || selectedPresetId !== "all") {
      searchInput.value = "";
      selectedPresetId = "all";
      render();
    } else openSpecimenEditor();
  });
  app!.querySelector<HTMLButtonElement>("#backup-button")!.addEventListener("click", () => void exportBackup());
  app!.querySelector<HTMLButtonElement>("#restore-button")!.addEventListener("click", () => restoreFile.click());
  app!.querySelector<HTMLButtonElement>("#rename-collection")!.addEventListener("click", () => void renameCurrentCollection());
  app!.querySelector<HTMLButtonElement>("#delete-collection")!.addEventListener("click", () => void removeCurrentCollection());
  app!.querySelector<HTMLButtonElement>("#close-collection-dialog")!.addEventListener("click", () => closeDialog(collectionDialog, collectionForm));
  app!.querySelector<HTMLButtonElement>("#cancel-collection")!.addEventListener("click", () => closeDialog(collectionDialog, collectionForm));
  app!.querySelector<HTMLButtonElement>("#close-specimen-dialog")!.addEventListener("click", () => closeDialog(specimenDialog, specimenForm));
  app!.querySelector<HTMLButtonElement>("#cancel-specimen")!.addEventListener("click", () => closeDialog(specimenDialog, specimenForm));
  app!.querySelector<HTMLButtonElement>("#close-photo-viewer")!.addEventListener("click", () => photoViewer.close());
  collectionForm.addEventListener("submit", (event) => void submitCollection(event));
  specimenForm.addEventListener("submit", (event) => void submitSpecimen(event));
  showMore.addEventListener("click", () => {
    const firstNewRow = recordRows.children.length;
    visibleLimit += 250;
    renderTable();
    recordRows.children[firstNewRow]?.querySelector("button")?.focus();
  });
  searchInput.addEventListener("input", () => {
    visibleLimit = 250;
    renderTable();
  });
  presetFilter.addEventListener("change", () => {
    selectedPresetId = presetFilter.value;
    visibleLimit = 250;
    renderTable();
  });
  restoreFile.addEventListener("change", () => {
    const file = restoreFile.files?.[0];
    if (file) void importBackup(file);
  });
  packageFile.addEventListener("change", () => {
    const file = packageFile.files?.[0];
    if (file) void importPackage(file);
  });
  specimenCollection.addEventListener("change", () => {
    if (editingSpecimen) return;
    const collection = snapshot.user_data.collections.find(
      (item) => item.id === specimenCollection.value,
    );
    const preset = collection
      ? snapshot.metahub.presets.find((item) => item.id === collection.preset_id)
      : undefined;
    specimenPresetLabel.textContent = preset ? presetLabel(preset, snapshot.metahub.default_locale) : "";
    dynamicFields.replaceChildren();
    if (preset) {
      for (const field of preset.fields) {
        dynamicFields.append(
          field.type === "images" ? renderPhotoControls(field, []) : buildFieldControl(field, undefined),
        );
      }
    }
  });
  specimenDialog.addEventListener("cancel", (event) => {
    if (savingSpecimen) event.preventDefault();
  });
  specimenDialog.addEventListener("close", () => {
    editingSpecimen = null;
    existingPhotos = [];
    releaseObjectUrls();
  });
  photoViewer.addEventListener("close", () => {
    photoViewerRequest += 1;
    if (photoViewerObjectUrl) URL.revokeObjectURL(photoViewerObjectUrl);
    photoViewerObjectUrl = null;
    photoViewerImage.removeAttribute("src");
    photoViewerImage.alt = "";
    photoViewerImage.hidden = true;
    photoViewerStatus.textContent = "";
  });
}

async function boot(): Promise<void> {
  setBusy(true, "Открываю локальный каталог…");
  try {
    snapshot = await getSnapshot();
    app!.querySelector<HTMLSpanElement>("#environment-tag")!.textContent = isDesktopRuntime()
      ? "Локальное desktop-хранилище"
      : "Браузерный preview · IndexedDB";
    if (isDesktopRuntime()) {
      const installButton = makeElement("button", "", "Установить пакет метахаба");
      installButton.type = "button";
      installButton.addEventListener("click", () => packageFile.click());
      app!.querySelector<HTMLDivElement>(".heading-actions")!.prepend(installButton);
    }
    setupEvents();
    render();
    document.documentElement.dataset.appReady = "true";
  } catch (error) {
    setError(globalError, error instanceof Error ? error.message : String(error));
  } finally {
    setBusy(false);
  }
}

void boot();
