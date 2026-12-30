import type { Texts } from "..";

export const library: Texts["library"] = {
  usedBy: (names) => `使用するアプリ: ${names.join("、")}`,
  onPanel: "パネルに表示中",
  put: "パネルに表示",
  putOne: (name) => `パネルに表示: ${name}`,
  edit: "編集",
  editOne: (name) => `編集: ${name}`,
  duplicate: "複製",
  duplicateOne: (name) => `複製: ${name}`,
  rename: "タイトルを変更",
  renameOne: (name) => `タイトルを変更: ${name}`,
  titleField: "タイトル",
  gameField: "ゲームまたはアプリ（任意）",
  done: "完了",
  titleTooLong: "タイトルは 40 文字までです。",
  copiedSaved: (name) => `コピーは \`${name}\` の保存済みの内容です。保存していない変更は含まれません。`,
};
