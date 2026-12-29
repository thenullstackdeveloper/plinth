import type { Texts } from "..";

export const common: Texts["common"] = {
  builtIn: "Incluidas",
  myTemplates: "Mis plantillas",
  none: "(ninguna)",
  invalid: (name) => `${name} (no válida)`,
  locked: "Panel bloqueado: desbloquéalo para cambiar de plantilla",
  importProfile: "Importar perfil de Stream Deck…",
  reloadTemplates: "Recargar plantillas",
  openTemplatesFolder: "Abrir la carpeta de plantillas",
};
