import type { Texts } from "..";

export const library: Texts["library"] = {
  usedBy: (names) => `Используется в: ${names.join(", ")}`,
  onPanel: "На панели",
  put: "Поставить на панель",
  putOne: (name) => `Поставить на панель: ${name}`,
  edit: "Изменить",
  editOne: (name) => `Изменить: ${name}`,
  duplicate: "Дублировать",
  duplicateOne: (name) => `Дублировать: ${name}`,
  copiedSaved: (name) => `В копии то, что было сохранено в \`${name}\`, без твоих изменений.`,
};
