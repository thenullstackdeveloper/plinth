import type { Texts } from "..";

export const common: Texts["common"] = {
  builtIn: "Встроенные",
  myTemplates: "Мои шаблоны",
  none: "(нет)",
  invalid: (name) => `${name} (с ошибкой)`,
  locked: "Панель заблокирована: разблокируй её, чтобы сменить шаблон",
  importProfile: "Импорт профиля Stream Deck…",
  reloadTemplates: "Перезагрузить шаблоны",
  openTemplatesFolder: "Открыть папку с шаблонами",
};
