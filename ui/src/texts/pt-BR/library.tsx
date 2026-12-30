import type { Texts } from "..";

export const library: Texts["library"] = {
  usedBy: (names) => `Usado por ${names.join(", ")}`,
  onPanel: "No painel",
  put: "Colocar no painel",
  putOne: (name) => `Colocar no painel: ${name}`,
  edit: "Editar",
  editOne: (name) => `Editar ${name}`,
  duplicate: "Duplicar",
  duplicateOne: (name) => `Duplicar ${name}`,
  copiedSaved: (name) => `A cópia tem o que estava salvo em \`${name}\`, sem as suas mudanças.`,
};
