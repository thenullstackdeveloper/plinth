import type { Texts } from "..";

export const panel: Texts["panel"] = {
  quit: {
    title: "Выйти из Plinth?",
    text: "Панель закроется и перестанет нажимать клавиши.",
    cancel: "Отмена",
    confirm: "Выйти",
  },
  question: {
    title: (asked) => `Сменить на \`${asked}\`?`,
    text: (app, uses) => `${app}: шаблон \`${uses}\`.`,
    keep: (onPanel) => `Оставить \`${onPanel}\``,
    change: "Сменить",
  },
  failed: {
    press: (button) => `«${button}»: не сработало`,
    page: "Страница не сменилась",
    load: "Панель не загрузилась",
    plugin: (name) => `${name}: выключено в Plinth`,
  },
  templateError: {
    title: (name) => `\`${name}\` не загружается`,
    close: "Закрыть",
  },
  noValue: "нет данных",
  levelSaid: (level) => (level === "warn" ? "предупреждение" : "тревога"),
  page: "Страница",
  sidebar: "Боковая панель",
  where: {
    page: (page, pages) => `Страница ${page} из ${pages}`,
    pageNamed: (page, pages, name) => `Страница ${page} из ${pages}: ${name}`,
    folder: (path) => `Папка ${path}`,
    folderNamed: (path, name) => `Папка ${path}: ${name}`,
    folderPage: (path, page, pages) => `Папка ${path}, страница ${page} из ${pages}`,
    folderPageNamed: (path, page, pages, name) => `Папка ${path}, страница ${page} из ${pages}: ${name}`,
  },
};
