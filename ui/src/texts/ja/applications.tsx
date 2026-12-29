import type { Texts } from "..";

export const applications: Texts["applications"] = {
  title: "アプリ",
  listed: "テンプレートのあるアプリ",
  empty: "ゲームやアプリのテンプレートを選ぶと、使用中に自動で表示されます。",
  add: "アプリを追加…",
  templateFor: (name) => `${name} のテンプレート`,
  choose: "テンプレートを選択…",
  chooseToAdd: "テンプレートを選ぶとアプリを追加できます",
  remove: "外す",
  removeOne: (name) => `${name} を外す`,
  back: "戻る",
  adding: "アプリの追加",
  noneOpen: "ほかのアプリは開いていません。",
  launcher: "ランチャーで起動する場合は、先にゲームを開き、ランチャーではなくゲームを選んでください。",
  file: "ファイルを選択…",
  cancel: "キャンセル",
};
