import type { Texts } from "..";
import { plural } from "../plural";

export const library: Texts["library"] = {
  usedBy: (names) => `${plural("es", names.length, { one: "La usa", other: "La usan" })} ${names.join(", ")}`,
  onPanel: "En el panel",
  put: "Poner en el panel",
  putOne: (name) => `Poner en el panel: ${name}`,
  edit: "Editar",
  editOne: (name) => `Editar ${name}`,
  duplicate: "Duplicar",
  duplicateOne: (name) => `Duplicar ${name}`,
  copiedSaved: (name) => `La copia tiene lo guardado de \`${name}\`, sin tus cambios.`,
};
