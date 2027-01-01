import type { Texts } from "..";

export const panel: Texts["panel"] = {
  quit: {
    title: "¿Salir de Plinth?",
    text: "El panel se cierra y deja de enviar teclas.",
    cancel: "Cancelar",
    confirm: "Salir",
  },
  question: {
    title: (asked) => `¿Cambiar a \`${asked}\`?`,
    text: (app, uses) => `${app} usa \`${uses}\`.`,
    keep: (onPanel) => `Conservar \`${onPanel}\``,
    change: "Cambiar",
  },
  failed: {
    press: (button) => `«${button}» no funcionó`,
    page: "La página no cambió",
    load: "El panel no se cargó",
    plugin: (name) => `Plinth ha apagado ${name}`,
  },
  templateError: {
    title: (name) => `\`${name}\` no se cargó`,
    close: "Cerrar",
  },
  noValue: "sin dato",
  levelSaid: (level) => (level === "warn" ? "aviso" : "alarma"),
  page: "Página",
  sidebar: "Barra lateral",
  where: {
    page: (page, pages) => `Página ${page} de ${pages}`,
    pageNamed: (page, pages, name) => `Página ${page} de ${pages}: ${name}`,
    folder: (path) => `Carpeta ${path}`,
    folderNamed: (path, name) => `Carpeta ${path}: ${name}`,
    folderPage: (path, page, pages) => `Carpeta ${path}, página ${page} de ${pages}`,
    folderPageNamed: (path, page, pages, name) => `Carpeta ${path}, página ${page} de ${pages}: ${name}`,
  },
};
