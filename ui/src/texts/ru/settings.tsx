import type { Texts } from "..";
import { plural } from "../plural";

export const settings: Texts["settings"] = {
  sections: "Разделы",
  panel: "Панель",
  library: "Шаблоны",
  buttons: "Кнопки",
  applications: "Приложения",
  plugins: "Плагины",
  template: {
    title: "Шаблон",
    asking: (name) => `Ответь на панели: сменить на \`${name}\`?`,
    inUse: (app) => `Активно: ${app}.`,
    inUseOver: (app, name) => `Активно: ${app}. \`${name}\` вернётся при смене приложения.`,
    missing: (name) => `\`${name}\` вернётся вместе с монитором.`,
    refused: (name) => `\`${name}\` не на панели: не загружается или не помещается.`,
  },
  map: {
    title: "Где показывать панель",
    display: (name, size) => `${name}, ${size}`,
    mainDisplay: (name, size) => `${name}, ${size}, основной монитор`,
    main: (name) => `${name} · основной`,
    notConnected: (name) => `${name} · не подключён`,
    until: "Пока его нет, панель — окно на основном мониторе.",
    unfit: (name) => `${name}: ни один шаблон не помещается. Панель — окно на основном мониторе.`,
    fullScreenOn: (name) => `Во весь экран: ${name}`,
    fullScreenOnMain: "Во весь экран на основном мониторе",
    windowOn: (name) => `В окне: ${name}`,
    windowOnMain: "В окне на основном мониторе",
  },
  onScreen: { title: "Показывать панель на этом ПК", hint: "Без неё Plinth остаётся в трее" },
  shownAs: { title: "Показывать", fullScreen: "Во весь экран", window: "В окне" },
  sidebarSide: { title: "Боковая панель", left: "Слева", right: "Справа" },
  mouse: {
    title: "Не пускать мышь на панель",
    hint: "Только во весь экран и не на основном мониторе",
  },
  windows: {
    title: "Не пускать окна на панель",
    hint: "С панелью во весь экран уходят на основной монитор",
  },
  layout: { title: "Компоновка", fill: "Заполнить экран", fixed: "Фикс. размер" },
  keySize: {
    title: "Размер кнопок",
    small: "Малый",
    medium: "Средний",
    large: "Большой",
    onlyFixed: "Только для режима «Фикс. размер»",
    byTemplate: "Шаблон сам задаёт размер кнопок",
    any: "Размер всех кнопок",
    notLarge: "Большой не помещается",
    notLargeNow: "Большой пока не помещается",
    onlySmall: "Помещается только Малый",
    notMediumNow: "Средний пока не помещается",
    notLargeNorMediumNow: "Пока помещается только Малый",
    fits: (rows, cols) => {
      // After "до", the genitive.
      const row = plural("ru", rows, { one: "ряда", few: "рядов", many: "рядов", other: "ряда" });
      const key = plural("ru", cols, { one: "кнопки", few: "кнопок", many: "кнопок", other: "кнопки" });
      return `Помещается до ${rows} ${row} × ${cols} ${key}`;
    },
  },
  motion: {
    title: "Анимация",
    always: "Всегда",
    system: "Как в Windows",
    reduced: "Меньше движения",
    alwaysHint: "Сдвиг и зум, даже если Windows просит меньше движения",
    systemHint: "Сдвиг и зум, если Windows не просит меньше движения",
    reducedHint: "Затухание вместо сдвига и зума",
  },
  movingPictures: {
    title: "Движущиеся рисунки",
    quality: "Качество",
    balanced: "Баланс",
    performance: "Скорость",
    qualityHint: "Как нарисованы",
    balancedHint: "10 кадров в секунду, где возможно",
    performanceHint: "Неподвижны",
  },
  language: {
    title: "Язык · Language",
    system: (name) => `Как в системе (${name})`,
  },
  check: {
    title: "Проверка шаблона",
    none: "С контрастом всё в порядке",
    more: (n) => `и ещё ${n}`,
    languages: (names) => `Языки: ${names.join(", ")}`,
    missing: (name, n) =>
      `${name}: ${plural("ru", n, { one: `${n} текста нет`, few: `${n} текстов нет`, many: `${n} текстов нет`, other: `${n} текста нет` })}`,
    button: (id, text, background, ratio, needed) =>
      `${id} · ${text} на ${background} · ${ratio}:1 (нужно ${needed}:1)`,
    theme: (text, background, ratio, needed) =>
      `тема · ${text} на ${background} · ${ratio}:1 (нужно ${needed}:1)`,
    widget: (widget, what) => `${widget}: ${what}`,
    widgets: {
      notRead: "«widget.yaml» — это ссылка, или его не удаётся открыть",
      notYaml: "«widget.yaml» — не YAML, который Plinth может прочитать, поэтому он не используется",
      tooLarge: "«widget.yaml» больше 64 КБ, поэтому он не используется",
      unknownVersion: "в «widget.yaml» нет «version: 1», поэтому он не используется",
      tooMany: "используется только «widget.yaml» первых 16 виджетов, а этот идёт дальше",
      unknownKey: (at) => `«${at}» не место в «widget.yaml»`,
      unknownLook: (look) => `у него нет рисунка «${look}»`,
      unknownPart: (look, part) => `у ${look} нет «${part}»`,
      unknownSetting: (setting) => `у него нет настройки «${setting}»`,
      wrongKind: (at) => `«${at}» записано не так, как нужно`,
      outOfRange: (at) => `у «${at}» недопустимое значение`,
      imageNotRead: (at) => `изображения для «${at}» нет, или его нельзя использовать`,
      crossed: (at) => `«${at}» не ниже второго порога, поэтому используется значение поменьше`,
      missing: (button) => `в Plinth нет этого виджета, а его просит кнопка «${button}»`,
      contrast: (look, part, level, ratio, needed) =>
        `${look}, ${{ ok: "в покое", warn: "при предупреждении", alarm: "при тревоге" }[level]} · «${part}» на клавише · ${ratio}:1 (нужно ${needed}:1)`,
      overImage: (look) => `под ${look} есть изображение, поэтому контраст цветов измерить нельзя`,
    },
  },
};
