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
  copiedSaved: (name) => `Kopia zawiera to, co było zapisane w \`${name}\`, bez twoich zmian.`,
};
