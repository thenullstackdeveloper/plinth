import type { Texts } from "..";

export const applications: Texts["applications"] = {
  title: "Aplicaciones",
  listed: "Aplicaciones con plantilla",
  empty: "Elige una plantilla para un juego o una aplicación, y aparecerá cuando la uses.",
  add: "Añadir aplicación…",
  templateFor: (name) => `Plantilla para ${name}`,
  choose: "Elige una plantilla…",
  chooseToAdd: "Elige una plantilla para añadir la aplicación",
  remove: "Quitar",
  removeOne: (name) => `Quitar ${name}`,
  back: "Volver",
  adding: "Añadir una aplicación",
  noneOpen: "No hay otra aplicación abierta.",
  launcher: "¿Se abre desde un lanzador? Abre primero el juego y elígelo aquí, no el lanzador.",
  file: "Elegir un archivo…",
  cancel: "Cancelar",
};
