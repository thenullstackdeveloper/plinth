import type { Texts } from "..";

export const common: Texts["common"] = {
  builtIn: "標準",
  myTemplates: "マイテンプレート",
  none: "(なし)",
  invalid: (name) => `${name} (エラー)`,
  locked: "パネルはロック中: テンプレートの変更にはロック解除が必要",
  importProfile: "Stream Deck プロファイルをインポート…",
  reloadTemplates: "テンプレートを再読込",
  openTemplatesFolder: "テンプレートフォルダーを開く",
};
