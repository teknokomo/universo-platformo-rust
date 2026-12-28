use dioxus::prelude::*;
use serde::Deserialize;

const FIXTURE: &str = include_str!("../../shared/benchmark-items.jsonl");
const STYLE: &str = include_str!("../../shared/benchmark.css");

#[derive(Clone, Debug, Deserialize, PartialEq)]
struct Record {
    id: String,
    kind: String,
    name: String,
    issuer: String,
    year: u16,
}

fn kind_name(kind: &str) -> &'static str {
    match kind {
        "coin" => "Монета",
        "banknote" => "Бона",
        "stamp" => "Марка",
        _ => "Неизвестно",
    }
}

fn load_records() -> Vec<Record> {
    FIXTURE
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

fn normalize_search_text(value: &str) -> String {
    value.trim().to_lowercase().replace('ё', "е")
}

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut records = use_signal(load_records);
    let mut query = use_signal(String::new);
    let mut filter_kind = use_signal(|| "all".to_string());
    let mut show_form = use_signal(|| false);
    let mut name = use_signal(String::new);
    let mut kind = use_signal(|| "coin".to_string());
    let mut issuer = use_signal(String::new);
    let mut year = use_signal(|| "2026".to_string());
    let mut selected_photos = use_signal(Vec::<String>::new);

    let query_text = normalize_search_text(&query());
    let selected_kind = filter_kind();
    let all_records = records.read();
    let total = all_records.len();
    let matching: Vec<Record> = all_records
        .iter()
        .filter(|record| {
            let searchable = normalize_search_text(&format!(
                "{} {} {}",
                record.name, record.issuer, record.year
            ));
            (query_text.is_empty() || searchable.contains(&query_text))
                && (selected_kind == "all" || record.kind == selected_kind)
        })
        .cloned()
        .collect();
    let matching_count = matching.len();
    let visible: Vec<Record> = matching.into_iter().take(100).collect();
    drop(all_records);
    let selected_names = selected_photos();

    rsx! {
        style { "{STYLE}" }
        div { class: "app-shell",
            header { class: "topbar",
                div { class: "brand",
                    span { class: "brand-mark", "К" }
                    span { "Universo Platformo" }
                }
                span { class: "prototype-tag", "Изолированный прототип · Dioxus" }
            }
            div { class: "workspace",
                aside { class: "sidebar", "aria-label": "Навигация приложения",
                    p { class: "eyebrow", "Приложение" }
                    button { class: "nav-item", r#type: "button", "aria-current": "page", "Мои коллекции" }
                    p { class: "sidebar-note", "Данные демонстрационные. Изменения этого прототипа не сохраняются после перезапуска." }
                }
                main {
                    div { class: "page-heading",
                        div {
                            h1 { "Управление коллекциями" }
                            p { class: "subtitle", "Ваши предметы — в одном каталоге" }
                        }
                        button {
                            class: "primary",
                            r#type: "button",
                            onclick: move |_| show_form.set(true),
                            "Добавить предмет"
                        }
                    }
                    section { class: "card", "aria-label": "Каталог предметов",
                        div { class: "toolbar",
                            div { class: "field search",
                                label { r#for: "search", "Поиск по названию или эмитенту" }
                                input {
                                    id: "search",
                                    r#type: "search",
                                    placeholder: "Например, Россия или монета",
                                    autocomplete: "off",
                                    value: "{query}",
                                    oninput: move |event| query.set(event.value()),
                                }
                            }
                            div { class: "field",
                                label { r#for: "kind-filter", "Тип предмета" }
                                select {
                                    id: "kind-filter",
                                    value: "{filter_kind}",
                                    onchange: move |event| filter_kind.set(event.value()),
                                    option { value: "all", "Все типы" }
                                    option { value: "coin", "Монеты" }
                                    option { value: "banknote", "Боны" }
                                    option { value: "stamp", "Марки" }
                                }
                            }
                        }
                        div { class: "table-wrap",
                            table {
                                caption { class: "assistive-only", "Предметы демонстрационного каталога" }
                                thead { tr {
                                    th { scope: "col", "Название" }
                                    th { scope: "col", "Тип" }
                                    th { scope: "col", "Эмитент" }
                                    th { scope: "col", "Год" }
                                } }
                                tbody {
                                    for record in visible {
                                        tr { key: "{record.id}",
                                            td { class: "record-name", "{record.name}" }
                                            td { span { class: "kind-chip", "{kind_name(&record.kind)}" } }
                                            td { "{record.issuer}" }
                                            td { "{record.year}" }
                                        }
                                    }
                                }
                            }
                            if matching_count == 0 {
                                p { class: "empty-state", "Ничего не найдено. Измените поиск или фильтр." }
                            }
                        }
                        footer { class: "list-footer",
                            span { "aria-live": "polite", "{matching_count} из {total} предметов" }
                            span { "Показаны первые 100 совпадений" }
                        }
                    }
                }
            }
            if show_form() {
                dialog {
                    id: "benchmark-dialog",
                    class: "form-dialog",
                    "aria-labelledby": "dialog-title",
                    onmounted: move |_| {
                        document::eval("document.getElementById('benchmark-dialog').showModal()");
                    },
                    oncancel: move |_| show_form.set(false),
                    form {
                        class: "form-content",
                        onsubmit: move |event| {
                            event.prevent_default();
                            let new_name = name().trim().to_string();
                            if new_name.is_empty() {
                                return;
                            }
                            let new_record = Record {
                                id: format!("specimen-local-{}", records.read().len()),
                                kind: kind(),
                                name: new_name,
                                issuer: if issuer().trim().is_empty() {
                                    "Не указан".to_string()
                                } else {
                                    issuer().trim().to_string()
                                },
                                year: year().parse().unwrap_or(2026),
                            };
                            records.write().insert(0, new_record);
                            name.set(String::new());
                            kind.set("coin".to_string());
                            issuer.set(String::new());
                            year.set("2026".to_string());
                            selected_photos.set(Vec::new());
                            show_form.set(false);
                            query.set(String::new());
                            filter_kind.set("all".to_string());
                        },
                        div { class: "dialog-heading",
                            h2 { id: "dialog-title", "Новый предмет" }
                            button {
                                r#type: "button",
                                "aria-label": "Закрыть форму",
                                onclick: move |_| show_form.set(false),
                                "Закрыть"
                            }
                        }
                        div { class: "field",
                            label { r#for: "record-name", "Название" }
                            input {
                                id: "record-name",
                                name: "name",
                                required: true,
                                value: "{name}",
                                oninput: move |event| name.set(event.value()),
                            }
                        }
                        div { class: "field",
                            label { r#for: "record-kind", "Тип предмета" }
                            select {
                                id: "record-kind",
                                name: "kind",
                                value: "{kind}",
                                onchange: move |event| kind.set(event.value()),
                                option { value: "coin", "Монета" }
                                option { value: "banknote", "Бона" }
                                option { value: "stamp", "Марка" }
                            }
                        }
                        div { class: "field",
                            label { r#for: "record-issuer", "Страна или эмитент" }
                            input {
                                id: "record-issuer",
                                name: "issuer",
                                value: "{issuer}",
                                oninput: move |event| issuer.set(event.value()),
                            }
                        }
                        div { class: "field",
                            label { r#for: "record-year", "Год" }
                            input {
                                id: "record-year",
                                name: "year",
                                r#type: "number",
                                min: "1",
                                max: "2099",
                                value: "{year}",
                                oninput: move |event| year.set(event.value()),
                            }
                        }
                        div { class: "field",
                            label { r#for: "record-photos", "Фотографии предмета" }
                            input {
                                id: "record-photos",
                                name: "photos",
                                r#type: "file",
                                accept: "image/*",
                                multiple: true,
                                onchange: move |event| {
                                    selected_photos.set(
                                        event.files().iter().map(|file| file.name()).collect()
                                    );
                                },
                            }
                            p { class: "photo-names",
                                if selected_names.is_empty() {
                                    "Файлы не выбраны"
                                } else {
                                    "{selected_names.join(\", \")}"
                                }
                            }
                        }
                        div { class: "form-actions",
                            button {
                                r#type: "button",
                                onclick: move |_| show_form.set(false),
                                "Отмена"
                            }
                            button { class: "primary", r#type: "submit", "Сохранить предмет" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{load_records, normalize_search_text};

    #[test]
    fn shared_fixture_contains_ten_thousand_rows_and_an_e_yo_pair() {
        let records = load_records();
        assert_eq!(records.len(), 10_000);
        assert_eq!(records[0].name, "Монета Ёлка 1900 №00000");
        assert_eq!(records[1].name, "Бона Елка 1901 №00001");
        assert!(
            records
                .iter()
                .filter(|record| normalize_search_text(&record.name).contains("елка"))
                .count()
                >= 2
        );
    }

    #[test]
    fn search_normalizes_cyrillic_e_and_yo() {
        assert_eq!(normalize_search_text(" ЁЛКА "), "елка");
        assert_eq!(normalize_search_text("елка"), "елка");
    }
}
