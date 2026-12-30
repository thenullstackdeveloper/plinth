import type { Texts } from "..";

export const library: Texts["library"] = {
  usedBy: (names) => `Genutzt von ${names.join(", ")}`,
  onPanel: "Auf dem Panel",
  put: "Aufs Panel legen",
  putOne: (name) => `Aufs Panel legen: ${name}`,
  edit: "Bearbeiten",
  editOne: (name) => `Bearbeiten: ${name}`,
  duplicate: "Duplizieren",
  duplicateOne: (name) => `Duplizieren: ${name}`,
  rename: "Titel ändern",
  renameOne: (name) => `Titel ändern: ${name}`,
  titleField: "Titel",
  gameField: "Spiel oder Programm (optional)",
  done: "Fertig",
  titleTooLong: "Ein Titel hat höchstens 40 Zeichen.",
  copiedSaved: (name) => `Die Kopie enthält den gespeicherten Stand von \`${name}\`, ohne deine Änderungen.`,
};
