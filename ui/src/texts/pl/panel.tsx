import type { Texts } from "..";

export const panel: Texts["panel"] = {
  quit: {
    title: "Wyjść z Plinth?",
    text: "Panel zamknie się i przestanie wysyłać klawisze.",
    cancel: "Anuluj",
    confirm: "Wyjdź",
  },
  question: {
    title: (asked) => `Włączyć szablon \`${asked}\`?`,
    text: (app, uses) => `${app} ma szablon \`${uses}\`.`,
    keep: (onPanel) => `Zostaw: \`${onPanel}\``,
    change: "Włącz",
  },
  failed: {
    press: (button) => `Nie zadziałało: „${button}”`,
    page: "Strona się nie zmieniła",
    load: "Panel się nie wczytał",
    plugin: (name) => `Plinth wyłączył ${name}`,
  },
  templateError: {
    title: (name) => `Nie wczytano \`${name}\``,
    close: "Zamknij",
  },
  noValue: "brak odczytu",
  levelSaid: (level) => (level === "warn" ? "ostrzeżenie" : "stan alarmowy"),
  page: "Strona",
  sidebar: "Pasek boczny",
  where: {
    page: (page, pages) => `Strona ${page} z ${pages}`,
    pageNamed: (page, pages, name) => `Strona ${page} z ${pages}: ${name}`,
    folder: (path) => `Folder ${path}`,
    folderNamed: (path, name) => `Folder ${path}: ${name}`,
    folderPage: (path, page, pages) => `Folder ${path}, strona ${page} z ${pages}`,
    folderPageNamed: (path, page, pages, name) => `Folder ${path}, strona ${page} z ${pages}: ${name}`,
  },
};
