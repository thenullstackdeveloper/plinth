import type { Texts } from "..";

export const common: Texts["common"] = {
  builtIn: "기본 제공",
  myTemplates: "내 템플릿",
  none: "(없음)",
  invalid: (name) => `${name} (잘못됨)`,
  locked: "패널 잠김: 템플릿을 바꾸려면 잠금을 해제하세요",
  importProfile: "Stream Deck 프로필 가져오기…",
  reloadTemplates: "템플릿 다시 불러오기",
  openTemplatesFolder: "템플릿 폴더 열기",
};
