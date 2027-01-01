import type { Texts } from "..";

export const panel: Texts["panel"] = {
  quit: {
    title: "Plinth 종료할까요?",
    text: "패널이 닫히고 더 이상 키를 보내지 않아요.",
    cancel: "취소",
    confirm: "종료",
  },
  question: {
    title: (asked) => `\`${asked}\`(으)로 변경할까요?`,
    text: (app, uses) => `${app} 템플릿: \`${uses}\``,
    keep: (onPanel) => `\`${onPanel}\` 유지`,
    change: "변경",
  },
  failed: {
    press: (button) => `“${button}” 버튼 작동 실패`,
    page: "페이지 전환 실패",
    load: "패널 불러오기 실패",
    plugin: (name) => `Plinth에서 끔: ${name}`,
  },
  templateError: {
    title: (name) => `\`${name}\` 불러오기 실패`,
    close: "닫기",
  },
  noValue: "데이터 없음",
  levelSaid: (level) => (level === "warn" ? "경고" : "알람"),
  page: "페이지",
  sidebar: "사이드바",
  where: {
    page: (page, pages) => `${pages}페이지 중 ${page}페이지`,
    pageNamed: (page, pages, name) => `${pages}페이지 중 ${page}페이지: ${name}`,
    folder: (path) => `폴더 ${path}`,
    folderNamed: (path, name) => `폴더 ${path}: ${name}`,
    folderPage: (path, page, pages) => `폴더 ${path}, ${pages}페이지 중 ${page}페이지`,
    folderPageNamed: (path, page, pages, name) => `폴더 ${path}, ${pages}페이지 중 ${page}페이지: ${name}`,
  },
};
