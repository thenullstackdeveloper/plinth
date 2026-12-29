import type { Texts } from "..";

export const common: Texts["common"] = {
  builtIn: "Wbudowane",
  myTemplates: "Moje szablony",
  none: "(brak)",
  invalid: (name) => `${name} (błędny)`,
  locked: "Panel zablokowany: odblokuj go, aby zmienić szablon",
  importProfile: "Importuj profil Stream Deck…",
  reloadTemplates: "Odśwież szablony",
  openTemplatesFolder: "Otwórz folder szablonów",
};
