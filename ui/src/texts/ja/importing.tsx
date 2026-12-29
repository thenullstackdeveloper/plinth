import type { Texts } from "..";

export const importing: Texts["importing"] = {
  title: "Stream Deck プロファイルをインポート",
  becomes: (profile, template, pages, buttons) => (
    <>
      {profile} からテンプレート {template} を作成します ({pages} ページ、ボタン {buttons} 個)。
    </>
  ),
  nothing: (profile) => (
    <>
      {profile} にはインポートできるものがないため、テンプレートは作成されません。レポートを保存すると、除外された内容と理由をすべて残せます。
    </>
  ),
  everything: "プロファイルの内容をすべてインポートします。",
  shortcuts: "ショートカットはプロファイルのままインポートされます。アプリの言語が違うと、キーも違うことがあります。",
  lost: "除外",
  changed: "変更あり",
  contrast: "コントラスト",
  untitled: "無題",
  cell: (page, row, col) => `${page}、${row} 行 ${col} 列`,
  launchers: {
    title: "ランチャー",
    hint: "テンプレートのボタンで開くものです。インポートするとすべて launchers.json に追加され、チェックしたものだけが表示されます。",
    warning: "Plinth の外にあるものを開きます",
  },
  importedHere: (path) => <>{path} にインポートしました。通知領域の「マイテンプレート」にあります。</>,
  importedElsewhere: (path) => (
    <>
      {path} にインポートしました。通知領域で選ぶには、テンプレートを「マイテンプレート」に移動してください (「テンプレートフォルダーを開く」)。
    </>
  ),
  saved: (path) => <>保存しました: {path}</>,
  cancel: "キャンセル",
  accept: "インポート",
  saveReport: "レポートを保存…",
  close: "閉じる",
};
