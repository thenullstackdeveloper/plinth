import type { Texts } from "..";

export const plugins: Texts["plugins"] = {
  none: "Plinth에 플러그인이 없어요.",
  byPlinth: "Plinth 제공",
  on: "켜짐",
  off: "꺼짐",
  turnedOff: "Plinth가 껐어요.",
  tryAgain: "다시 시도하려면 켜세요.",
  unread: "읽을 수 있을 때까지는 기본값이에요. 여기서 무엇이든 바꾸면 다시 시도해요.",
  less: (name) => `“${name}” 낮추기`,
  more: (name) => `“${name}” 높이기`,
  asItComes: "기본값",
  ofTemplate: (title) => `템플릿: ${title}`,
  yours: "내 설정",
  backTo: (value) => `되돌리기: ${value}`,
  moved: (value) => `원래 값은 ${value}이에요. 다른 한계와 엇갈리지 않게 옮겼어요.`,
  yoursMoved: "다른 한계와 엇갈리지 않게 옮겼어요.",
  note: "템플릿에 자체 값이 있으면 어느 템플릿인지 여기에 나와요. 내 설정이 항상 우선해요.",
  usedBy: (templates) => {
    const all = templates.map(({ title, buttons }) => `${title} (${buttons}개 버튼)`);
    return `사용하는 템플릿: ${all.join(", ")}.`;
  },
  unused: "사용하는 템플릿이 없어요.",
};
