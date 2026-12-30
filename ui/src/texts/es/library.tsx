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
  rename: "Cambiar el título",
  renameOne: (name) => `Cambiar el título de ${name}`,
  titleField: "Título",
  gameField: "Juego o programa (opcional)",
  done: "Listo",
  titleTooLong: "Un título tiene como máximo 40 caracteres.",
  copiedSaved: (name) => `La copia tiene lo guardado de \`${name}\`, sin tus cambios.`,
  newOne: "Nueva plantilla",
  startFrom: "Empezar desde",
  blank: "En blanco",
  blankHas: "En blanco trae una página con la hora y una barra lateral con Atrás, Bloquear, Ratón y Salir.",
  create: "Crear",
  cancel: "Cancelar",
  madeAs: (asked, title) => `Ya había una plantilla llamada \`${asked}\`: la nueva es \`${title}\`.`,
  madeLocked: (title) => `\`${title}\` está en tus plantillas. Desbloquea el panel para ponerla en él.`,
  madeNotPut: (title) => `\`${title}\` está en tus plantillas, pero no en el panel.`,
};
