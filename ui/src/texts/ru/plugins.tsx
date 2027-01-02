import type { Texts } from "..";
import { plural } from "../plural";

export const plugins: Texts["plugins"] = {
  none: "В Plinth нет плагинов.",
  byPlinth: "От Plinth",
  on: "Вкл.",
  off: "Выкл.",
  turnedOff: "Plinth выключил его.",
  tryAgain: "Включи, чтобы попробовать снова.",
  unread: "Пока его не удаётся прочитать, здесь значения по умолчанию. Измени что-нибудь, чтобы попробовать снова.",
  less: (name) => `Уменьшить «${name}»`,
  more: (name) => `Увеличить «${name}»`,
  asItComes: "По умолчанию",
  ofTemplate: (title) => `Шаблон: ${title}`,
  yours: "Твоё",
  backTo: (value) => `Вернуть ${value}`,
  moved: (value) => `Было ${value}. Сдвинуто, чтобы не пересечь другой предел.`,
  yoursMoved: "Сдвинуто, чтобы не пересечь другой предел.",
  note: "Если у шаблона своё число, здесь видно, какой это шаблон. Твоё всегда важнее.",
  usedBy: (templates) => {
    const all = templates.map(({ title, buttons }) => `${title} (${buttons} ${plural("ru", buttons, { one: "кнопка", few: "кнопки", many: "кнопок", other: "кнопки" })})`);
    return `Используется в шаблонах: ${all.join(", ")}.`;
  },
  unused: "Ни один шаблон его не использует.",
};
