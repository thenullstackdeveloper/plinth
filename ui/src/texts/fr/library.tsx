import type { Texts } from "..";

export const library: Texts["library"] = {
  usedBy: (names) => `Utilisé par ${names.join(", ")}`,
  onPanel: "Sur le panneau",
  put: "Mettre sur le panneau",
  putOne: (name) => `Mettre sur le panneau: ${name}`,
  edit: "Modifier",
  editOne: (name) => `Modifier ${name}`,
  duplicate: "Dupliquer",
  duplicateOne: (name) => `Dupliquer ${name}`,
  rename: "Changer le titre",
  renameOne: (name) => `Changer le titre de ${name}`,
  titleField: "Titre",
  gameField: "Jeu ou programme (facultatif)",
  done: "Terminé",
  titleTooLong: "Un titre a 40 caractères au maximum.",
  copiedSaved: (name) => `La copie contient ce qui était enregistré dans \`${name}\`, sans vos changements.`,
};
