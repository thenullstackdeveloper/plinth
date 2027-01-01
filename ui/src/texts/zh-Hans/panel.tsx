import type { Texts } from "..";

export const panel: Texts["panel"] = {
  quit: {
    title: "要退出 Plinth 吗？",
    text: "面板会关闭，并停止发送按键。",
    cancel: "取消",
    confirm: "退出",
  },
  question: {
    title: (asked) => `要切换到 \`${asked}\` 吗？`,
    text: (app, uses) => `“${app}”使用 \`${uses}\`。`,
    keep: (onPanel) => `保留 \`${onPanel}\``,
    change: "切换",
  },
  failed: {
    press: (button) => `“${button}”没有生效`,
    page: "页面没有切换",
    load: "面板未能加载",
    plugin: (name) => `Plinth 已关闭 ${name}`,
  },
  templateError: {
    title: (name) => `\`${name}\` 未能加载`,
    close: "关闭",
  },
  noValue: "无数据",
  levelSaid: (level) => (level === "warn" ? "警告" : "报警"),
  page: "页面",
  sidebar: "侧边栏",
  where: {
    page: (page, pages) => `第 ${page} 页，共 ${pages} 页`,
    pageNamed: (page, pages, name) => `第 ${page} 页，共 ${pages} 页：${name}`,
    folder: (path) => `文件夹 ${path}`,
    folderNamed: (path, name) => `文件夹 ${path}：${name}`,
    folderPage: (path, page, pages) => `文件夹 ${path}，第 ${page} 页，共 ${pages} 页`,
    folderPageNamed: (path, page, pages, name) => `文件夹 ${path}，第 ${page} 页，共 ${pages} 页：${name}`,
  },
};
