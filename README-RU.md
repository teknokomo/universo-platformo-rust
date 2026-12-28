# Universo Platformo Rust

[English version](README.md)

Universo Platformo — модульная платформа для проектирования, функционирования и развития организаций, цифровых сервисов, операционных процессов, пространств знаний и, в перспективе, роботизированного производства. Она объединяет возможности систем классов ERP и CMS, Universo Kiberplano для согласованного планирования и исполнения, а также Universo MMOOMM для виртуальных миров, моделирования и цифровых двойников.

## Состояние проекта

[Universo Platformo React](https://github.com/teknokomo/universo-platformo-react) — основная, активно развиваемая эталонная реализация на React, Express, TypeScript и Supabase (PostgreSQL). Она определяет текущий функционал платформы и служит основой для альтернативных реализаций.

Этот репозиторий предназначен для самостоятельной реализации Universo Platformo на Rust. Для «Управления коллекциями» 0.1.0 выбран стек **Tauri 2 + DOM-интерфейс на TypeScript + Rust-крейты предметной логики и runtime**; решение зафиксировано в [ADR 0002](docs/adr/0002-tauri-for-v0.1.0.md). Сравнение Dioxus, приёмка мобильных платформ, а также исследование БД/ORM отложены и не являются обещаниями версии 0.1.0. Целевые настольные образы — Windows 10 22H2 x64 и Ubuntu 26.04 LTS x64; их приёмка остаётся условием выпуска и описана в `docs/releases/`. Прежнее направление Yew / Actix Web не является обязательной архитектурой. React служит эталоном поведения; совместимость структуры его пакетов и форматов не предполагается.

## Задачи разработки

- Воспроизвести актуальный функционал платформы и её внешнее поведение на выбранном технологическом стеке.
- Перед проектированием каждого модуля изучать эталонную реализацию, её предметные модели, API, права доступа, хранение данных, миграции и тесты.
- Обеспечивать функциональную совместимость и совместимость данных там, где этого требуют общие контракты, применяя устоявшиеся инженерные практики выбранного стека.
- Фиксировать ревизию эталонной реализации и поэтапно подтверждать функциональное соответствие документированными критериями приёмки и тестами.
- Поддерживать документацию на английском и русском языках.

## Методология разработки

Разработка ведётся по спецификациям: принятое поведение — в `docs/specs/`, одно предлагаемое изменение — в `docs/changes/`, технические решения — в `docs/adr/`, подтверждённые регрессии со связью на проверки — в `docs/invariants/`. См. [инструкции агентам](AGENTS.md) и [цикл разработки](docs/engineering-workflow.md).

Принятые срезы реализации описаны в `docs/changes/`. Контракты метахаба и ZIP-поставки v1 проверяются в `crates/metahub-contract` и `crates/distribution-package`. Нативный Linux smoke проходит; для подготовки релиза собираются Debian-пакет и Windows x64 NSIS installer с настроенной офлайн-поставкой WebView2. Приёмка установщиков на целевых ОС и межсистемное восстановление остаются release gates и перечислены в `docs/releases/0.1.0.ru.md`. Просмотр в браузере не считается доказательством desktop-сборки.

### Как проверить MVP «Управление коллекциями»

В release candidate 0.1.0 входят локальный runtime каталога на Rust, создание/установка проверенных пакетов v1 и выбранный UI на Tauri + TypeScript.

```sh
cd prototypes/tauri
pnpm dev
```

Это запускает **браузерный preview** на IndexedDB. Его JSON-резервная копия предназначена только для preview: она не устанавливает ZIP-пакеты и не совпадает с форматом нативного хранилища/резервной копии. Desktop-приложение сохраняет файлы `.upbackup` в папку «Загрузки» пользователя. Сборка frontend: `pnpm build`; для native-разработки — `pnpm tauri:dev`. В Ubuntu Debian-пакет release candidate собирается командой `pnpm tauri:bundle:linux`. Windows NSIS installer кросс-собирается командой `pnpm tauri:build:windows`; в конфигурации включён офлайн-установщик WebView2. Эти артефакты остаются release candidates, пока не пройдены проверки из `docs/releases/0.1.0.ru.md`.

Запустить Linux native UI smoke-сценарий (установка/отклонение пакета, встроенные и добавленные метахабом пресеты, коллекция/предмет с двумя фото, просмотр, удаление/восстановление фото, поиск, backup/restore и перезапуск):

```sh
cd prototypes/tauri
sudo apt install webkitgtk-webdriver xvfb xauth
cargo install tauri-driver --locked
pnpm test:e2e:linux
```

Тест использует `WebKitWebDriver` и отдельный временный каталог данных и загрузок; после успешного прогона каталог удаляется. Нативное приложение открывается на виртуальном X-дисплее, поэтому окно не появляется на рабочем столе. Для отладки с видимым окном запустите `pnpm test:e2e:linux:visible`.

Для кросс-сборки Windows NSIS installer из Linux (результат всё равно нужно проверить на Windows 10):

```sh
sudo apt install clang llvm lld nsis
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin --locked
cd prototypes/tauri
pnpm tauri:build:windows
```

Installer создаётся в `src-tauri/target/x86_64-pc-windows-msvc/release/bundle/nsis/`. Этот cross-build создаёт NSIS `.exe`; MSI можно собрать только в Windows.

Создать проверенный пакет поставки из корня репозитория:

```sh
cargo run --manifest-path crates/distribution-package/Cargo.toml --bin upkg -- \
  distribution metahubs/collections-basic/metahub.json /path/to/collections.upkg
```

Пакет можно установить из desktop-приложения. Linux native smoke прошёл; установка Windows и межсистемное восстановление остаются release gates. Windows NSIS-пакет не подписан; поведение SmartScreen и доверия издателю не входит в эту MVP-проверку.

Для сборки desktop-прототипа в Ubuntu установите нативные зависимости Tauri; пакет `libglib2.0-dev` содержит нужный `gobject-2.0.pc`:

```sh
sudo apt update
sudo apt install build-essential pkg-config libglib2.0-dev libgtk-3-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev \
  libssl-dev libxdo-dev curl wget file
pkg-config --modversion gobject-2.0
```

Для разработки под Windows установите Microsoft C++ Build Tools с workload **Desktop development with C++** и проверьте наличие WebView2 Runtime. Это зависимости для сборки, а не готовые исполняемые файлы приложения.

## Связанные проекты

- [Universo Platformo React](https://github.com/teknokomo/universo-platformo-react) — основная эталонная реализация.
- [Universo MMOOMM PlayCanvas](https://github.com/teknokomo/universo-mmoomm-playcanvas) — репозиторий продукта MMOOMM.
- [Universo Platformo React Contracts](https://github.com/teknokomo/universo-platformo-react-contracts) — общие контракты текущей интеграции Platformo/PlayCanvas. Перед их использованием в других реализациях необходимо изучить область их применения.

Сайт проекта: [universo.pro](https://universo.pro).
