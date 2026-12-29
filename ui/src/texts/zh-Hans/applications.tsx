import type { Texts } from "..";

export const applications: Texts["applications"] = {
  title: "应用",
  listed: "已设置模板的应用",
  empty: "为游戏或应用选一个模板，使用时就会自动显示。",
  add: "添加应用…",
  templateFor: (name) => `“${name}”的模板`,
  choose: "选择模板…",
  chooseToAdd: "选择模板后即可添加此应用",
  remove: "移除",
  removeOne: (name) => `移除“${name}”`,
  back: "返回",
  adding: "添加应用",
  noneOpen: "没有打开其他应用。",
  launcher: "游戏要从启动器打开？请先打开游戏，再在这里选择游戏，不要选启动器。",
  file: "选择文件…",
  cancel: "取消",
};
