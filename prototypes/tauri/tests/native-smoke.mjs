import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import {
  mkdtemp,
  mkdir,
  readFile,
  readdir,
  rm,
  stat,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { deflateSync } from "node:zlib";
import { Key, remote } from "webdriverio";

const projectDirectory = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const repositoryDirectory = path.resolve(projectDirectory, "../..");
const executable =
  process.env.TAURI_TEST_BINARY ??
  path.join(
    projectDirectory,
    "src-tauri",
    "target",
    "release",
    "universo-platformo-collections",
  );
const testRoot = await mkdtemp(path.join(tmpdir(), "universo-collections-e2e-"));
const home = path.join(testRoot, "home");
const downloads = path.join(home, "Downloads");
const xdgData = path.join(testRoot, "data");
const xdgConfig = path.join(testRoot, "config");
const xdgCache = path.join(testRoot, "cache");
const xdgState = path.join(testRoot, "state");
const fixtureDirectory = path.join(testRoot, "fixtures");
const distributionPackage = path.join(fixtureDirectory, "collections-distribution.upkg");
const metahubOnlyPackage = path.join(fixtureDirectory, "collections-metahub-only.upkg");
const invalidPackage = path.join(fixtureDirectory, "invalid-package.upkg");
const updatedMetahub = path.join(fixtureDirectory, "metahub-1.0.1.json");
const extendedMetahub = path.join(fixtureDirectory, "metahub-1.0.2.json");
const extendedDistributionPackage = path.join(
  fixtureDirectory,
  "collections-distribution-with-extra-preset.upkg",
);

await Promise.all(
  [downloads, xdgData, xdgConfig, xdgCache, xdgState, fixtureDirectory].map((directory) =>
    mkdir(directory, { recursive: true }),
  ),
);
await writeFile(
  path.join(xdgConfig, "user-dirs.dirs"),
  'XDG_DOWNLOAD_DIR="$HOME/Downloads"\n',
);

function crc32(bytes) {
  let crc = 0xffffffff;
  for (const byte of bytes) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) {
      crc = (crc >>> 1) ^ (crc & 1 ? 0xedb88320 : 0);
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data) {
  const kind = Buffer.from(type, "ascii");
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const checksum = Buffer.alloc(4);
  checksum.writeUInt32BE(crc32(Buffer.concat([kind, data])));
  return Buffer.concat([length, kind, data, checksum]);
}

function pngWithColor(red, green, blue) {
  const width = 8;
  const height = 8;
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  header[9] = 6;

  const scanlines = Buffer.alloc(height * (1 + width * 4));
  for (let y = 0; y < height; y += 1) {
    const row = y * (1 + width * 4);
    scanlines[row] = 0;
    for (let x = 0; x < width; x += 1) {
      const pixel = row + 1 + x * 4;
      scanlines[pixel] = red;
      scanlines[pixel + 1] = green;
      scanlines[pixel + 2] = blue;
      scanlines[pixel + 3] = 255;
    }
  }

  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    pngChunk("IHDR", header),
    pngChunk("IDAT", deflateSync(scanlines)),
    pngChunk("IEND", Buffer.alloc(0)),
  ]);
}

const frontPhoto = path.join(fixtureDirectory, "photo-front.png");
const backPhoto = path.join(fixtureDirectory, "photo-back.png");
await Promise.all([
  writeFile(frontPhoto, pngWithColor(35, 115, 82)),
  writeFile(backPhoto, pngWithColor(192, 154, 78)),
  writeFile(invalidPackage, "this is not a valid ZIP package"),
]);

function buildPackage(profile, metahubPath, packagePath) {
  const result = spawnSync(
    "cargo",
    [
      "run",
      "--quiet",
      "--manifest-path",
      path.join(repositoryDirectory, "crates/distribution-package/Cargo.toml"),
      "--bin",
      "upkg",
      "--",
      profile,
      metahubPath,
      packagePath,
    ],
    {
      cwd: repositoryDirectory,
      encoding: "utf8",
      timeout: 600_000,
    },
  );
  assert.equal(
    result.status,
    0,
    `Could not create the ${profile} package fixture:\n${result.stdout}\n${result.stderr}`,
  );
}

const sourceMetahub = path.join(repositoryDirectory, "metahubs/collections-basic/metahub.json");
const metahubDocument = JSON.parse(await readFile(sourceMetahub, "utf8"));
const updatedMetahubDocument = { ...metahubDocument, revision: "1.0.1" };
const extendedMetahubDocument = {
  ...metahubDocument,
  revision: "1.0.2",
  presets: [
    ...metahubDocument.presets,
    {
      id: "field-notes",
      labels: { en: "Field notes", ru: "Полевые записи" },
      fields: [
        {
          id: "name",
          type: "text",
          labels: { en: "Name", ru: "Название" },
          required: true,
          searchable: true,
        },
        {
          id: "catalog-code",
          type: "text",
          labels: { en: "Catalogue code", ru: "Каталожный номер" },
          required: false,
          searchable: true,
        },
        {
          id: "year",
          type: "text",
          labels: { en: "Period", ru: "Период" },
          required: true,
          searchable: true,
        },
        {
          id: "verified",
          type: "boolean",
          labels: { en: "Verified", ru: "Проверено" },
          required: true,
          searchable: true,
        },
        {
          id: "notes",
          type: "multiline",
          labels: { en: "Notes", ru: "Заметки" },
          required: false,
          searchable: true,
        },
        {
          id: "photos",
          type: "images",
          labels: { en: "Photos", ru: "Фотографии" },
          required: false,
          searchable: false,
        },
      ],
    },
  ],
};
await writeFile(updatedMetahub, JSON.stringify(updatedMetahubDocument, null, 2));
await writeFile(extendedMetahub, JSON.stringify(extendedMetahubDocument, null, 2));
buildPackage("distribution", sourceMetahub, distributionPackage);
buildPackage("metahub-only", updatedMetahub, metahubOnlyPackage);
buildPackage("distribution", extendedMetahub, extendedDistributionPackage);

const driverBinary = process.env.TAURI_DRIVER ?? "tauri-driver";
const driverEnvironment = {
  ...process.env,
  HOME: home,
  XDG_DATA_HOME: xdgData,
  XDG_CONFIG_HOME: xdgConfig,
  XDG_CACHE_HOME: xdgCache,
  XDG_STATE_HOME: xdgState,
};

let driver;
let browser;
let passed = false;
let driverOutput = "";

function logStep(message) {
  console.log(`  ✓ ${message}`);
}

async function waitForDriver() {
  const deadline = Date.now() + 30_000;
  while (Date.now() < deadline) {
    if (driver.exitCode !== null) {
      throw new Error(`tauri-driver exited before becoming ready:\n${driverOutput}`);
    }
    try {
      const response = await fetch("http://127.0.0.1:4444/status");
      if (response.ok) return;
    } catch {
      // The driver is still starting.
    }
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  throw new Error(`Timed out waiting for tauri-driver:\n${driverOutput}`);
}

async function startApplicationSession() {
  return remote({
    hostname: "127.0.0.1",
    port: 4444,
    path: "/",
    logLevel: "warn",
    connectionRetryTimeout: 30_000,
    capabilities: {
      "tauri:options": {
        application: executable,
      },
    },
  });
}

async function waitUntil(condition, message, timeout = 15_000) {
  await browser.waitUntil(condition, { timeout, timeoutMsg: message });
}

async function waitForBackupDownload() {
  const deadline = Date.now() + 15_000;
  while (Date.now() < deadline) {
    const fileName = (await readdir(downloads)).find((name) => name.endsWith(".upbackup"));
    if (fileName) {
      const filePath = path.join(downloads, fileName);
      if ((await stat(filePath)).size > 0) return filePath;
    }
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  throw new Error(`The native backup was not saved to ${downloads}`);
}

async function countRows() {
  return (await browser.$$("#record-rows tr")).length;
}

async function setInputFiles(selector, filePaths) {
  const files = await Promise.all(
    filePaths.map(async (filePath) => ({
      name: path.basename(filePath),
      type: path.extname(filePath).toLowerCase() === ".png" ? "image/png" : "application/zip",
      base64: (await readFile(filePath)).toString("base64"),
    })),
  );
  await browser.execute(
    (inputSelector, selectedFiles) => {
      const input = document.querySelector(inputSelector);
      if (!(input instanceof HTMLInputElement) || input.type !== "file") {
        throw new Error(`File input was not found: ${inputSelector}`);
      }
      const transfer = new DataTransfer();
      for (const selected of selectedFiles) {
        const binary = atob(selected.base64);
        const bytes = Uint8Array.from(binary, (character) => character.charCodeAt(0));
        transfer.items.add(new File([bytes], selected.name, { type: selected.type }));
      }
      input.files = transfer.files;
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.dispatchEvent(new Event("change", { bubbles: true }));
    },
    selector,
    files,
  );
}

async function openPhotoViewer(index = 0, expectedColor = [35, 115, 82, 255]) {
  const buttons = await browser.$$("#specimen-dialog .photo-preview-button");
  await buttons[index].click();
  await waitUntil(
    async () =>
      browser.execute((expected) => {
        const image = document.querySelector("#photo-viewer-image");
        if (!(image instanceof HTMLImageElement) || image.hidden || !image.complete ||
            image.naturalWidth !== 8 || image.naturalHeight !== 8) return false;
        const canvas = document.createElement("canvas");
        const context = canvas.getContext("2d");
        context.drawImage(image, 0, 0);
        const actual = context.getImageData(0, 0, 1, 1).data;
        return expected.every((channel, index) => channel === actual[index]);
      }, expectedColor),
    "The desktop photo viewer did not render the uploaded image",
  );
  await browser.$("#close-photo-viewer").click();
  await waitUntil(
    async () => (await browser.$("#photo-viewer").getAttribute("open")) === null,
    "The photo viewer did not close",
  );
}

async function searchFor(query, expectedNames) {
  await browser.execute((value) => {
    const input = document.querySelector("#search");
    input.value = value;
    input.dispatchEvent(new Event("input", { bubbles: true }));
  }, query);
  assert.deepEqual(
    await browser.execute(() => Array.from(
      document.querySelectorAll("#record-rows .record-name-cell button"),
      (button) => button.textContent,
    )),
    expectedNames,
  );
}

async function verifyBothPhotos() {
  assert.equal((await browser.$$("#specimen-dialog .photo-preview-button")).length, 2);
  await openPhotoViewer();
  await openPhotoViewer(1, [192, 154, 78, 255]);
}

async function createSpecimen(name, notes, photos = []) {
  await browser.$("#add-specimen").click();
  await browser.$("#specimen-field-name").addValue(name);
  await browser.$("#specimen-field-year").addValue("2026");
  await browser.$("#specimen-field-notes").addValue(notes);
  if (photos.length) await setInputFiles("#new-photos", photos);
  await browser.$("#specimen-form button[type='submit']").click();
  await waitUntil(
    async () => (await browser.$("#record-rows").getText()).includes(name),
    `The specimen "${name}" was not saved`,
  );
  await waitUntil(
    async () => (await browser.$("#specimen-dialog").getAttribute("open")) === null,
    `The form for "${name}" did not close after saving`,
  );
}

async function createCollection(name, presetId) {
  await browser.$("#add-collection").click();
  await browser.$("#collection-name").addValue(name);
  await browser.$("#collection-preset").selectByAttribute("value", presetId);
  await browser.$("#collection-form button[type='submit']").click();
  await waitUntil(
    async () =>
      browser.execute(() =>
        document.querySelector("#collection-nav")?.textContent?.includes(name) ?? false,
      ),
    `The "${name}" collection was not created`,
  );
}

async function verifyPresetForm(expectedLabel) {
  await browser.$("#add-specimen").click();
  await waitUntil(
    async () => (await browser.$("#specimen-dialog").getAttribute("open")) !== null,
    `The ${expectedLabel} form did not open`,
  );
  assert.equal(
    (await browser.$("#specimen-preset-label").getText()).toLocaleLowerCase("ru"),
    expectedLabel.toLocaleLowerCase("ru"),
  );
  for (const fieldId of ["name", "year", "notes"]) {
    assert.equal(
      await browser.$(`#specimen-field-${fieldId}`).isExisting(),
      true,
      `${expectedLabel} form is missing the ${fieldId} field`,
    );
  }
  assert.equal(await browser.$("#new-photos").isExisting(), true);
  await browser.$("#cancel-specimen").click();
  await waitUntil(
    async () => (await browser.$("#specimen-dialog").getAttribute("open")) === null,
    `The ${expectedLabel} form did not close`,
  );
}

async function verifyAdditionalPresetForm() {
  await createCollection("E2E дополнительный пресет", "field-notes");
  await browser.$("#add-specimen").click();
  await waitUntil(
    async () => (await browser.$("#specimen-dialog").getAttribute("open")) !== null,
    "The additional preset form did not open",
  );
  assert.equal(
    (await browser.$("#specimen-preset-label").getText()).toLocaleLowerCase("ru"),
    "Полевые записи".toLocaleLowerCase("ru"),
  );
  assert.equal(await browser.$("#specimen-field-name").isExisting(), true);
  assert.equal(await browser.$("#specimen-field-catalog-code").isExisting(), true);
  assert.equal(
    (await browser.$('label[for="specimen-field-catalog-code"]').getText()).toLocaleLowerCase("ru"),
    "Каталожный номер".toLocaleLowerCase("ru"),
  );
  await browser.$("#specimen-field-name").addValue("Custom preset fixture");
  await browser.$("#specimen-field-catalog-code").addValue("UP-CUSTOM-01");
  await browser.$("#specimen-field-year").addValue("Начало XX века");
  await browser.$("#specimen-form button[type='submit']").click();
  await waitUntil(
    async () => (await browser.$("#record-rows").getText()).includes("UP-CUSTOM-01"),
    "The additional preset field value was not saved and rendered",
  );

  await browser.$('button[aria-label="Изменить предмет: Custom preset fixture"]').click();
  assert.equal(await browser.$("#specimen-field-catalog-code").getValue(), "UP-CUSTOM-01");
  assert.equal(await browser.$("#specimen-field-year").getValue(), "Начало XX века");
  assert.equal(await browser.$("#specimen-field-verified").isSelected(), false);
  await browser.keys(Key.Escape);
  await waitUntil(
    async () => (await browser.$("#specimen-dialog").getAttribute("open")) === null,
    "The specimen form did not close with the Escape key",
  );
}

async function installPackage(packagePath, expectedToast) {
  await browser
    .$("//button[normalize-space(.)='Установить пакет метахаба']")
    .click();
  await setInputFiles("#package-file", [packagePath]);
  await waitUntil(
    async () => (await browser.$("#toast-region").getText()).includes(expectedToast),
    `Package installation did not report "${expectedToast}"`,
  );
}

try {
  console.log("Linux native Tauri UI smoke test");
  console.log(`  executable: ${executable}`);
  console.log(`  isolated data: ${xdgData}`);

  driver = spawn(driverBinary, [], {
    cwd: projectDirectory,
    env: driverEnvironment,
    stdio: ["ignore", "pipe", "pipe"],
  });
  driver.stdout.on("data", (chunk) => {
    driverOutput += chunk.toString();
    if (driverOutput.length > 12_000) driverOutput = driverOutput.slice(-12_000);
  });
  driver.stderr.on("data", (chunk) => {
    driverOutput += chunk.toString();
    if (driverOutput.length > 12_000) driverOutput = driverOutput.slice(-12_000);
  });

  await waitForDriver();
  browser = await startApplicationSession();
  await waitUntil(
    async () => (await browser.$("#environment-tag").getText()).includes("desktop-хранилище"),
    "The native Tauri UI did not finish loading",
  );
  logStep("native window opened with isolated test data");

  await installPackage(distributionPackage, "Пакет установлен");
  await installPackage(metahubOnlyPackage, "Ревизия метахаба зарегистрирована");
  await installPackage(distributionPackage, "Эта ревизия уже установлена");
  logStep("installed a distribution, registered a metahub-only revision, and verified idempotent reinstall");

  await createCollection("E2E коллекция", "coins");
  await verifyPresetForm("Монеты");
  await createCollection("E2E боны", "banknotes");
  await verifyPresetForm("Боны");
  await createCollection("E2E марки", "stamps");
  await verifyPresetForm("Марки");
  await browser
    .$("//button[contains(@class, 'collection-nav-item') and contains(., 'E2E коллекция')]")
    .click();
  logStep("created a coin collection");

  await createSpecimen("Монета Ёлка 2026", "Заметка для поиска: южный берег", [
    frontPhoto,
    backPhoto,
  ]);
  await browser.$('button[aria-label="Изменить предмет: Монета Ёлка 2026"]').click();
  await waitUntil(
    async () => (await browser.$$("#specimen-dialog .photo-preview-button")).length === 2,
    "Both local photos were not copied into application storage",
  );
  logStep("saved a specimen with year, notes, and two local photos");

  const recordsBeforeRejectedPackage = await browser.$("#record-rows").getText();
  await setInputFiles("#package-file", [invalidPackage]);
  await waitUntil(
    async () =>
      (await browser.$("#global-error").getText()).includes("Пакет отклонён проверкой"),
    "An invalid package did not produce the localized actionable error",
  );
  assert.equal(await browser.$("#record-rows").getText(), recordsBeforeRejectedPackage);
  assert.match(recordsBeforeRejectedPackage, /2 фото/);
  logStep("rejected a malformed package with a localized error and preserved the specimen and photos");

  await openPhotoViewer();
  logStep("opened the stored photo in the native viewer");

  const removePhoto = browser.$("#specimen-dialog .photo-remove-button");
  await removePhoto.click();
  assert.equal(await removePhoto.getText(), "Восстановить");
  assert.equal(await removePhoto.getAttribute("aria-pressed"), "true");
  await removePhoto.click();
  assert.equal(await removePhoto.getText(), "Удалить");
  assert.equal(await removePhoto.getAttribute("aria-pressed"), "false");
  await browser.$("#specimen-form button[type='submit']").click();
  await waitUntil(
    async () => (await browser.$("#record-rows").getText()).includes("2 фото"),
    "Photo restore did not preserve both photos when saving",
  );
  logStep("verified the explicit delete/restore photo action");

  const originalName = "Монета Ёлка 2026";
  await createSpecimen("Другой предмет", "Другие заметки");
  await searchFor("елка", [originalName]);
  await searchFor("южный берег", [originalName]);
  await searchFor("нет такого предмета", []);
  await searchFor("", [originalName, "Другой предмет"]);
  logStep("verified search across name (е/ё) and notes");

  await browser.$("#backup-button").click();
  await waitUntil(
    async () => (await browser.$("#toast-region").getText()).includes("Резервная копия сохранена"),
    "The backup button did not report a successful native save",
  );
  const backupPath = await waitForBackupDownload();
  const downloadedBytes = await readFile(backupPath);
  assert.equal(downloadedBytes.subarray(0, 2).toString("ascii"), "PK");
  logStep("created and captured a native ZIP backup from the UI");

  await createSpecimen("Временная запись после копии", "Должна исчезнуть после восстановления");
  await browser.execute(() => {
    window.confirm = () => true;
  });
  await setInputFiles("#restore-file", [backupPath]);
  await waitUntil(
    async () =>
      countRows().then(
        async (count) =>
          count === 2 &&
          (await browser.$("#record-rows").getText()).includes("Монета Ёлка 2026") &&
          !(await browser.$("#record-rows").getText()).includes("Временная запись"),
      ),
    "Restoring the backup did not return the saved catalog snapshot",
  );
  await browser.$('button[aria-label="Изменить предмет: Монета Ёлка 2026"]').click();
  await verifyBothPhotos();
  logStep("restored the backup and verified post-backup changes were replaced");

  await browser.deleteSession();
  browser = undefined;
  browser = await startApplicationSession();
  await waitUntil(
    async () => (await browser.$("#environment-tag").getText()).includes("desktop-хранилище"),
    "The app did not reopen after restart",
  );
  await waitUntil(
    async () =>
      countRows().then(
        async (count) =>
          count === 2 &&
          (await browser.$("#record-rows").getText()).includes("Монета Ёлка 2026"),
      ),
    "The restored collection and specimen did not persist after restart",
  );
  await searchFor("елка", [originalName]);
  await searchFor("южный берег", [originalName]);
  await searchFor("нет такого предмета", []);
  await searchFor("", [originalName, "Другой предмет"]);
  await browser.$('button[aria-label="Изменить предмет: Монета Ёлка 2026"]').click();
  assert.equal(await browser.$("#specimen-field-year").getValue(), "2026");
  assert.equal(
    await browser.$("#specimen-field-notes").getValue(),
    "Заметка для поиска: южный берег",
  );
  await verifyBothPhotos();
  logStep("restarted the native app and verified records and photos persisted");
  await browser.$("#cancel-specimen").click();
  await waitUntil(
    async () => (await browser.$("#specimen-dialog").getAttribute("open")) === null,
    "The persisted specimen form did not close before the metahub update",
  );

  await installPackage(extendedDistributionPackage, "Пакет установлен");
  await verifyAdditionalPresetForm();
  logStep(
    "installed a compatible metahub update and verified an additional localized preset and field without UI code changes",
  );

  const horizontalOverflow = await browser.execute(
    () => document.documentElement.scrollWidth > document.documentElement.clientWidth,
  );
  assert.equal(horizontalOverflow, false, "The native catalog has horizontal overflow");
  logStep("verified the native catalog has no horizontal overflow");

  passed = true;
  console.log("PASS: Linux native smoke scenario completed.");
} catch (error) {
  console.error("FAIL: Linux native smoke scenario.");
  console.error(error);
  if (browser) {
    try {
      console.error(
        "Current UI state:",
        await browser.execute(() => ({
          nav: document.querySelector("#collection-nav")?.textContent,
          collectionError: document.querySelector("#collection-error")?.textContent,
          globalError: document.querySelector("#global-error")?.textContent,
          collectionDialogOpen: document.querySelector("#collection-dialog")?.open,
        })),
      );
    } catch {
      // The WebDriver session may have exited unexpectedly.
    }
  }
  if (driverOutput) console.error(`tauri-driver output:\n${driverOutput}`);
  throw error;
} finally {
  if (browser) {
    try {
      await browser.deleteSession();
    } catch {
      // The WebDriver session may already have exited after an assertion failure.
    }
  }
  if (driver && driver.exitCode === null) {
    driver.kill("SIGTERM");
    await Promise.race([
      new Promise((resolve) => driver.once("exit", resolve)),
      new Promise((resolve) => setTimeout(resolve, 1_500)),
    ]);
    if (driver.exitCode === null) driver.kill("SIGKILL");
  }
  if (passed) {
    await rm(testRoot, { recursive: true, force: true });
  } else {
    console.error(`Test data and artifacts retained at ${testRoot}`);
  }
}
