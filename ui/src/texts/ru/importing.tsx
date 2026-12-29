import type { Texts } from "..";
import { plural } from "../plural";

export const importing: Texts["importing"] = {
  title: "Импорт профиля Stream Deck",
  becomes: (profile, template, pages, buttons) => {
    const page = plural("ru", pages, { one: "страница", few: "страницы", many: "страниц", other: "страницы" });
    const button = plural("ru", buttons, { one: "кнопка", few: "кнопки", many: "кнопок", other: "кнопки" });
    return (
      <>
        Из профиля {profile} получится шаблон {template}: {pages} {page} и {buttons} {button}.
      </>
    );
  },
  nothing: (profile) => (
    <>
      В профиле {profile} нет ничего, что Plinth может импортировать, поэтому шаблона не будет. Сохрани отчёт: в нём
      всё, что не вошло, и почему.
    </>
  ),
  everything: "Профиль импортируется целиком.",
  shortcuts: "Сочетания клавиш останутся как в профиле: приложению на другом языке могут быть нужны другие.",
  lost: "Не вошло",
  changed: "Изменено",
  contrast: "Контраст",
  untitled: "Без названия",
  cell: (page, row, col) => `${page}, ряд ${row}, столбец ${col}`,
  launchers: {
    title: "Ярлыки",
    hint: "Их открывают кнопки шаблона. Импорт добавит все ярлыки в твой launchers.json, но покажет только отмеченные.",
    warning: "Открывает что-то вне Plinth",
  },
  importedHere: (path) => <>Импортировано в {path}. Шаблон ищи в меню трея, в разделе «Мои шаблоны».</>,
  importedElsewhere: (path) => (
    <>
      Импортировано в {path}. Чтобы выбрать шаблон в трее, перенеси его в «Мои шаблоны» («Открыть папку с шаблонами»).
    </>
  ),
  saved: (path) => <>Сохранено в {path}.</>,
  cancel: "Отмена",
  accept: "Импорт",
  saveReport: "Сохранить отчёт…",
  close: "Закрыть",
};
