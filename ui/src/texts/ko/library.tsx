import type { Texts } from "..";

export const library: Texts["library"] = {
  usedBy: (names) => `사용하는 앱: ${names.join(", ")}`,
  onPanel: "패널에 표시 중",
  put: "패널에 표시",
  putOne: (name) => `패널에 표시: ${name}`,
  edit: "편집",
  editOne: (name) => `편집: ${name}`,
  duplicate: "복제",
  duplicateOne: (name) => `복제: ${name}`,
  rename: "제목 바꾸기",
  renameOne: (name) => `제목 바꾸기: ${name}`,
  titleField: "제목",
  gameField: "게임 또는 프로그램(선택)",
  done: "완료",
  titleTooLong: "제목은 40자까지 쓸 수 있어요.",
  copiedSaved: (name) => `복사본에는 \`${name}\`의 저장된 내용만 있어요. 저장하지 않은 변경은 빠져 있어요.`,
};
