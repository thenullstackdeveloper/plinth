import type { Texts } from "..";

export const library: Texts["library"] = {
  usedBy: (names) => `使用它的应用：${names.join("、")}`,
  onPanel: "在面板上",
  put: "放到面板上",
  putOne: (name) => `放到面板上：${name}`,
  edit: "编辑",
  editOne: (name) => `编辑：${name}`,
  duplicate: "复制一份",
  duplicateOne: (name) => `复制一份：${name}`,
  copiedSaved: (name) => `副本包含 \`${name}\` 已保存的内容，不含你的更改。`,
};
