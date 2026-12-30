import type { Texts } from "..";

export const library: Texts["library"] = {
  usedBy: (names) => `Używany przez: ${names.join(", ")}`,
  onPanel: "Na panelu",
  put: "Umieść na panelu",
  putOne: (name) => `Umieść na panelu: ${name}`,
  edit: "Edytuj",
  editOne: (name) => `Edytuj: ${name}`,
  duplicate: "Powiel",
  duplicateOne: (name) => `Powiel: ${name}`,
  rename: "Zmień tytuł",
  renameOne: (name) => `Zmień tytuł: ${name}`,
  titleField: "Tytuł",
  gameField: "Gra lub program (opcjonalnie)",
  done: "Gotowe",
  titleTooLong: "Tytuł może mieć najwyżej 40 znaków.",
  copiedSaved: (name) => `Kopia zawiera to, co było zapisane w \`${name}\`, bez twoich zmian.`,
};
