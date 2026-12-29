import type { Texts } from "..";

export const applications: Texts["applications"] = {
  title: "앱",
  listed: "템플릿이 있는 앱",
  empty: "게임이나 앱에 쓸 템플릿을 고르면, 그 게임이나 앱을 사용할 때 나타나요.",
  add: "앱 추가…",
  templateFor: (name) => `${name}용 템플릿`,
  choose: "템플릿 선택…",
  chooseToAdd: "앱을 추가하려면 템플릿을 선택하세요",
  remove: "제거",
  removeOne: (name) => `${name} 제거`,
  back: "뒤로",
  adding: "앱 추가",
  noneOpen: "열려 있는 다른 앱이 없어요.",
  launcher: "런처로 실행하는 게임인가요? 게임을 먼저 켠 다음, 런처 대신 게임을 고르세요.",
  file: "파일 선택…",
  cancel: "취소",
};
