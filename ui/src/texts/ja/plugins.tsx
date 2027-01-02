import type { Texts } from "..";

export const plugins: Texts["plugins"] = {
  none: "Plinth にプラグインはありません。",
  byPlinth: "Plinth 付属",
  on: "オン",
  off: "オフ",
  turnedOff: "Plinth がオフにしました。",
  tryAgain: "オンにすると、もう一度試します。",
  unread: "読み取れるまでは既定値を表示します。ここで何かを変更すると、もう一度試します。",
  less: (name) => `「${name}」を下げる`,
  more: (name) => `「${name}」を上げる`,
  asItComes: "既定",
  ofTemplate: (title) => `テンプレート: ${title}`,
  yours: "自分の設定",
  backTo: (value) => `${value} に戻す`,
  moved: (value) => `元は ${value} です。もう一方の限度と交差しないように動かしました。`,
  yoursMoved: "もう一方の限度と交差しないように動かしました。",
  note: "テンプレートに独自の値があるときは、ここにテンプレート名が出ます。自分の設定が常に優先されます。",
  usedBy: (templates) => {
    const all = templates.map(({ title, buttons }) => `${title} (${buttons} ボタン)`);
    return `使用中のテンプレート: ${all.join("、")}。`;
  },
  unused: "使用しているテンプレートはありません。",
};
