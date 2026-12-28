import fixture from "../../shared/benchmark-items.jsonl?raw";
import "../../shared/benchmark.css";

type Kind = "coin" | "banknote" | "stamp";

type RecordItem = {
  id: string;
  kind: Kind;
  name: string;
  issuer: string;
  year: number;
};

const kindLabels: Record<Kind, string> = {
  coin: "Монета",
  banknote: "Бона",
  stamp: "Марка",
};

const startedAt = performance.now();
const records: RecordItem[] = fixture
  .split(/\r?\n/u)
  .filter(Boolean)
  .map((line) => JSON.parse(line) as RecordItem);
const root = document.querySelector<HTMLDivElement>("#benchmark-root");
if (!root) throw new Error("Missing benchmark root");

root.innerHTML = `
  <div class="app-shell">
    <header class="topbar">
      <div class="brand"><span class="brand-mark" aria-hidden="true">T</span><span>Universo Platformo</span></div>
      <span class="prototype-tag">Изолированный прототип · Tauri + TypeScript</span>
    </header>
    <div class="workspace">
      <aside class="sidebar" aria-label="Навигация приложения">
        <p class="eyebrow">Прототип</p>
        <button class="nav-item" type="button" aria-current="page">Мои коллекции</button>
        <p class="sidebar-note">Общие 10 000 синтетических записей. Изменения формы хранятся только в памяти этой страницы.</p>
      </aside>
      <main>
        <div class="page-heading">
          <div>
            <p class="eyebrow">Локальный benchmark</p>
            <h1>Управление коллекциями</h1>
            <p class="subtitle">Поиск, фильтрация и форма поверх общего тестового набора</p>
          </div>
          <button class="primary" id="add-record" type="button">Добавить предмет</button>
        </div>
        <section class="card" aria-label="Каталог предметов">
          <div class="toolbar">
            <div class="field search">
              <label for="search">Поиск по названию или эмитенту</label>
              <input id="search" type="search" placeholder="Например, Россия или монета" autocomplete="off" />
            </div>
            <div class="field">
              <label for="kind-filter">Тип предмета</label>
              <select id="kind-filter">
                <option value="all">Все типы</option>
                <option value="coin">Монеты</option>
                <option value="banknote">Боны</option>
                <option value="stamp">Марки</option>
              </select>
            </div>
          </div>
          <div class="table-wrap">
            <table>
              <caption class="assistive-only">Предметы общего тестового каталога</caption>
              <thead>
                <tr><th scope="col">Название</th><th scope="col">Тип</th><th scope="col">Эмитент</th><th scope="col">Год</th></tr>
              </thead>
              <tbody id="record-rows"></tbody>
            </table>
            <p class="empty-state" id="empty-state" hidden>Ничего не найдено. Измените поиск или фильтр.</p>
          </div>
          <footer class="list-footer">
            <span id="result-count" aria-live="polite"></span>
            <span id="timing">Открытие: измеряю…</span>
          </footer>
        </section>
      </main>
    </div>
  </div>
  <dialog class="form-dialog" id="record-dialog" aria-labelledby="dialog-title">
    <form class="form-content" id="record-form">
      <div class="dialog-heading">
        <h2 id="dialog-title">Новый предмет</h2>
        <button id="close-dialog" type="button" aria-label="Закрыть форму">×</button>
      </div>
      <div class="field">
        <label for="record-name">Название</label>
        <input id="record-name" name="name" required autocomplete="off" />
      </div>
      <div class="field">
        <label for="record-kind">Тип предмета</label>
        <select id="record-kind" name="kind">
          <option value="coin">Монета</option>
          <option value="banknote">Бона</option>
          <option value="stamp">Марка</option>
        </select>
      </div>
      <div class="field">
        <label for="record-issuer">Страна или эмитент</label>
        <input id="record-issuer" name="issuer" />
      </div>
      <div class="field">
        <label for="record-year">Год</label>
        <input id="record-year" name="year" type="number" min="1" max="2099" value="2026" />
      </div>
      <div class="field">
        <label for="record-photos">Фотографии предмета</label>
        <input id="record-photos" name="photos" type="file" accept="image/*" multiple />
        <p class="photo-names" id="photo-names" aria-live="polite">Файлы не выбраны</p>
      </div>
      <div class="form-actions">
        <button id="cancel-dialog" type="button">Отмена</button>
        <button class="primary" type="submit">Сохранить предмет</button>
      </div>
    </form>
  </dialog>
`;

const queryInput = root.querySelector<HTMLInputElement>("#search")!;
const filterInput = root.querySelector<HTMLSelectElement>("#kind-filter")!;
const rows = root.querySelector<HTMLTableSectionElement>("#record-rows")!;
const resultCount = root.querySelector<HTMLSpanElement>("#result-count")!;
const timing = root.querySelector<HTMLSpanElement>("#timing")!;
const emptyState = root.querySelector<HTMLParagraphElement>("#empty-state")!;
const dialog = root.querySelector<HTMLDialogElement>("#record-dialog")!;
const form = root.querySelector<HTMLFormElement>("#record-form")!;
const fileInput = root.querySelector<HTMLInputElement>("#record-photos")!;
const photoNames = root.querySelector<HTMLParagraphElement>("#photo-names")!;

function normalize(value: string): string {
  return value.trim().toLocaleLowerCase("ru-RU").replaceAll("ё", "е");
}

function escapeHtml(value: string): string {
  return value.replace(/[&<>"']/gu, (character) => {
    const entities: Record<string, string> = {
      "&": "&amp;",
      "<": "&lt;",
      ">": "&gt;",
      '"': "&quot;",
      "'": "&#39;",
    };
    return entities[character]!;
  });
}

function renderRows(): void {
  const started = performance.now();
  const query = normalize(queryInput.value);
  const selectedKind = filterInput.value;
  const matching = records.filter((record) => {
    const searchable = normalize(`${record.name} ${record.issuer} ${record.year}`);
    return (
      (!query || searchable.includes(query)) &&
      (selectedKind === "all" || record.kind === selectedKind)
    );
  });
  rows.innerHTML = matching
    .slice(0, 100)
    .map(
      (record) => `<tr>
        <td class="record-name">${escapeHtml(record.name)}</td>
        <td><span class="kind-chip">${kindLabels[record.kind]}</span></td>
        <td>${escapeHtml(record.issuer)}</td>
        <td>${record.year}</td>
      </tr>`,
    )
    .join("");
  resultCount.textContent = `${matching.length.toLocaleString("ru-RU")} из ${records.length.toLocaleString("ru-RU")} предметов`;
  emptyState.hidden = matching.length > 0;
  timing.textContent = `Поиск + фильтр + первые 100 строк: ${(performance.now() - started).toFixed(2)} мс`;
}

root.querySelector<HTMLButtonElement>("#add-record")!.addEventListener("click", () => {
  form.reset();
  photoNames.textContent = "Файлы не выбраны";
  dialog.showModal();
  root.querySelector<HTMLInputElement>("#record-name")!.focus();
});
root.querySelector<HTMLButtonElement>("#close-dialog")!.addEventListener("click", () => dialog.close());
root.querySelector<HTMLButtonElement>("#cancel-dialog")!.addEventListener("click", () => dialog.close());
queryInput.addEventListener("input", renderRows);
filterInput.addEventListener("change", renderRows);
fileInput.addEventListener("change", () => {
  photoNames.textContent =
    Array.from(fileInput.files ?? []).map((file) => file.name).join(", ") || "Файлы не выбраны";
});
form.addEventListener("submit", (event) => {
  event.preventDefault();
  const name = root.querySelector<HTMLInputElement>("#record-name")!.value.trim();
  if (!name) return;
  const kind = root.querySelector<HTMLSelectElement>("#record-kind")!.value as Kind;
  const issuer = root.querySelector<HTMLInputElement>("#record-issuer")!.value.trim();
  const year = Number(root.querySelector<HTMLInputElement>("#record-year")!.value) || 2026;
  records.unshift({
    id: `specimen-local-${records.length}`,
    kind,
    name,
    issuer: issuer || "Не указан",
    year,
  });
  dialog.close();
  queryInput.value = "";
  filterInput.value = "all";
  renderRows();
});

renderRows();
timing.textContent = `Открытие и первый список: ${(performance.now() - startedAt).toFixed(2)} мс`;
root.dataset.appReady = "true";
