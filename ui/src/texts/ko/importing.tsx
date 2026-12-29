import type { Texts } from "..";

export const importing: Texts["importing"] = {
  title: "Stream Deck 프로필 가져오기",
  becomes: (profile, template, pages, buttons) => (
    <>
      {profile} 프로필로 {template} 템플릿을 만들어요. 페이지 {pages}개, 버튼 {buttons}개가 들어가요.
    </>
  ),
  nothing: (profile) => (
    <>
      {profile} 프로필에는 Plinth가 가져올 수 있는 항목이 없어서 템플릿을 만들지 않아요. 보고서를 저장하면 제외된 항목과
      그 이유를 모두 남길 수 있어요.
    </>
  ),
  everything: "프로필의 모든 항목을 가져와요.",
  shortcuts: "단축키는 프로필에 있는 그대로 가져와요. 다른 언어로 된 앱에서는 키가 다를 수 있어요.",
  lost: "제외됨",
  changed: "변경됨",
  contrast: "대비",
  untitled: "제목 없음",
  cell: (page, row, col) => `${page}, ${row}행 ${col}열`,
  launchers: {
    title: "실행 항목",
    hint: "템플릿의 버튼이 여는 항목이에요. 가져오면 모두 launchers.json에 추가되고, 선택한 항목만 표시돼요.",
    warning: "Plinth 외부의 항목을 열어요",
  },
  importedHere: (path) => <>{path}에 템플릿을 만들었어요. 트레이 메뉴의 내 템플릿에 있어요.</>,
  importedElsewhere: (path) => (
    <>{path}에 템플릿을 만들었어요. 트레이에서 고르려면 내 템플릿으로 옮기세요(템플릿 폴더 열기).</>
  ),
  saved: (path) => <>{path}에 저장했어요.</>,
  cancel: "취소",
  accept: "가져오기",
  saveReport: "보고서 저장…",
  close: "닫기",
};
