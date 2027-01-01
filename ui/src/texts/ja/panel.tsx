import type { Texts } from "..";

export const panel: Texts["panel"] = {
  quit: {
    title: "Plinth を終了しますか?",
    text: "パネルを閉じ、キーの送信を停止します。",
    cancel: "キャンセル",
    confirm: "終了",
  },
  question: {
    title: (asked) => `\`${asked}\` に変更しますか?`,
    text: (app, uses) => `${app} は \`${uses}\` を使用します。`,
    keep: (onPanel) => `\`${onPanel}\` のまま`,
    change: "変更",
  },
  failed: {
    press: (button) => `「${button}」が動作しません`,
    page: "ページを切り替えられません",
    load: "パネルを読み込めません",
    plugin: (name) => `${name} を Plinth がオフにしました`,
  },
  templateError: {
    title: (name) => `読み込みエラー: \`${name}\``,
    close: "閉じる",
  },
  noValue: "データなし",
  levelSaid: (level) => (level === "warn" ? "警告" : "アラーム"),
  page: "ページ",
  sidebar: "サイドバー",
  where: {
    page: (page, pages) => `${page}/${pages} ページ`,
    pageNamed: (page, pages, name) => `${page}/${pages} ページ: ${name}`,
    folder: (path) => `フォルダー ${path}`,
    folderNamed: (path, name) => `フォルダー ${path}: ${name}`,
    folderPage: (path, page, pages) => `フォルダー ${path}、${page}/${pages} ページ`,
    folderPageNamed: (path, page, pages, name) => `フォルダー ${path}、${page}/${pages} ページ: ${name}`,
  },
};
