import type { Texts } from "..";

export const importing: Texts["importing"] = {
  title: "导入 Stream Deck 配置文件",
  becomes: (profile, template, pages, buttons) => (
    <>
      {profile} 将转换为模板 {template}，包含 {pages} 个页面和 {buttons} 个按钮。
    </>
  ),
  nothing: (profile) => (
    <>
      {profile} 中没有 Plinth 可以导入的内容，因此不会生成模板。你可以保存报告，其中会列出所有未导入的内容及原因。
    </>
  ),
  everything: "配置文件中的所有内容都会导入。",
  shortcuts: "快捷键会按配置文件中的原样导入：其他语言的应用可能使用不同的按键。",
  lost: "未导入",
  changed: "有改动",
  contrast: "对比度",
  untitled: "未命名",
  cell: (page, row, col) => `${page}，第 ${row} 行，第 ${col} 列`,
  launchers: {
    title: "快捷方式",
    hint: "模板中的按钮会打开这些内容。导入时会全部添加到你的 launchers.json，但只显示你勾选的快捷方式。",
    warning: "会打开 Plinth 以外的内容",
  },
  importedHere: (path) => <>已导入到 {path}。你可以在托盘菜单的“我的模板”中找到它。</>,
  importedElsewhere: (path) => (
    <>已导入到 {path}。要在托盘中选用，请把它移到“我的模板”（“打开模板文件夹”）。</>
  ),
  saved: (path) => <>已保存到 {path}。</>,
  cancel: "取消",
  accept: "导入",
  saveReport: "保存报告…",
  close: "关闭",
};
