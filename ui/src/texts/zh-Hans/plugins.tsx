import type { Texts } from "..";

export const plugins: Texts["plugins"] = {
  none: "Plinth 没有插件。",
  byPlinth: "Plinth 自带",
  on: "已开启",
  off: "已关闭",
  turnedOff: "Plinth 已将其关闭。",
  tryAgain: "开启即可重试。",
  unread: "在能够读取之前，这里显示的是默认值。更改任意一项即可重试。",
  less: (name) => `调低“${name}”`,
  more: (name) => `调高“${name}”`,
  asItComes: "默认",
  ofTemplate: (title) => `模板：${title}`,
  yours: "你的设置",
  backTo: (value) => `恢复为 ${value}`,
  moved: (value) => `原为 ${value}。为避免越过另一个界限，已移动。`,
  yoursMoved: "为避免越过另一个界限，已移动。",
  note: "如果模板自带数值，这里会显示是哪个模板。你的设置始终优先。",
  usedBy: (templates) => {
    const all = templates.map(({ title, buttons }) => `${title}（${buttons} 个按钮）`);
    return `使用它的模板：${all.join("、")}。`;
  },
  unused: "没有模板使用它。",
};
