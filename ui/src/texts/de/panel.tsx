import type { Texts } from "..";

export const panel: Texts["panel"] = {
  quit: {
    title: "Plinth beenden?",
    text: "Das Panel schließt und sendet keine Tasten mehr.",
    cancel: "Abbrechen",
    confirm: "Beenden",
  },
  question: {
    title: (asked) => `Zu \`${asked}\` wechseln?`,
    text: (app, uses) => `${app} nutzt \`${uses}\`.`,
    keep: (onPanel) => `\`${onPanel}\` behalten`,
    change: "Wechseln",
  },
  failed: {
    press: (button) => `„${button}“ schlug fehl`,
    page: "Seite nicht gewechselt",
    load: "Panel nicht geladen",
    plugin: (name) => `Plinth hat ${name} ausgeschaltet`,
  },
  templateError: {
    title: (name) => `\`${name}\` nicht geladen`,
    close: "Schließen",
  },
  noValue: "kein Wert",
  levelSaid: (level) => (level === "warn" ? "Warnung" : "Alarm"),
  page: "Seite",
  sidebar: "Seitenleiste",
  where: {
    page: (page, pages) => `Seite ${page} von ${pages}`,
    pageNamed: (page, pages, name) => `Seite ${page} von ${pages}: ${name}`,
    folder: (path) => `Ordner ${path}`,
    folderNamed: (path, name) => `Ordner ${path}: ${name}`,
    folderPage: (path, page, pages) => `Ordner ${path}, Seite ${page} von ${pages}`,
    folderPageNamed: (path, page, pages, name) => `Ordner ${path}, Seite ${page} von ${pages}: ${name}`,
  },
};
