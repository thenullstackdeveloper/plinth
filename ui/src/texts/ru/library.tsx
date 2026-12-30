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
  rename: "Изменить название",
  renameOne: (name) => `Изменить название: ${name}`,
  titleField: "Название",
  gameField: "Игра или программа (необязательно)",
  done: "Готово",
  titleTooLong: "В названии может быть не больше 40 символов.",
  copiedSaved: (name) => `В копии то, что было сохранено в \`${name}\`, без твоих изменений.`,
};
