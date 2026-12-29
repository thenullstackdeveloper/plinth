import type { Texts } from "..";

export const applications: Texts["applications"] = {
  title: "Apps",
  listed: "Apps mit Vorlage",
  empty: "Gib einem Spiel oder einer App eine Vorlage. Sie erscheint, sobald du dorthin wechselst.",
  add: "App hinzufügen…",
  templateFor: (name) => `Vorlage für ${name}`,
  choose: "Vorlage wählen…",
  chooseToAdd: "Zum Hinzufügen Vorlage wählen",
  remove: "Entfernen",
  removeOne: (name) => `${name} entfernen`,
  back: "Zurück",
  adding: "App hinzufügen",
  noneOpen: "Keine andere App ist geöffnet.",
  launcher: "Start über einen Launcher? Öffne erst das Spiel und wähle es hier, nicht den Launcher.",
  file: "Datei wählen…",
  cancel: "Abbrechen",
};
