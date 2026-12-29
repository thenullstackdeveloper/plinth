import type { Texts } from "..";

export const common: Texts["common"] = {
  builtIn: "内置",
  myTemplates: "我的模板",
  none: "（无）",
  invalid: (name) => `${name}（无效）`,
  locked: "面板已锁定：解锁后才能切换模板",
  importProfile: "导入 Stream Deck 配置文件…",
  reloadTemplates: "重新加载模板",
  openTemplatesFolder: "打开模板文件夹",
};
