/** Runs in the page, before anything of it: it is given as text, so it uses nothing of this file. */
function atPace(each) {
  const sheet = new CSSStyleSheet();
  // Over what the page writes on the host of each drawing. Four seconds are the turn of Night Shift.
  sheet.replaceSync(
    each > 0
      ? `.plinth-widget__drawing > * { --w-steps: ${4 * each} !important; --w-turn: 4000ms !important; }
         .plinth-widget::before { animation-timing-function: steps(${each}) !important; }`
      : `.plinth-widget__drawing > * { --w-turn: 0s !important; }
         .plinth-widget::before { animation: none !important; }`,
  );
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  if (each === 0) return;
  // The page puts what never ends in step with the others, by its own pace: at this one they would not be drawn at once.
  const step = 1000 / each;
  const own = Object.getOwnPropertyDescriptor(Animation.prototype, "startTime");
  Object.defineProperty(Animation.prototype, "startTime", {
    ...own,
    set(time) {
      const isEndless = this.effect?.getComputedTiming().iterations === Infinity;
      own.set.call(this, isEndless && time !== null ? Math.floor(time / step) * step : time);
    },
  });
}

/**
 * The script that has the radars of the page, and the edge of their alarm, move `each` times each second, all at once, or not at
 * all with 0. It is for a measure: Plinth itself has one pace, and nobody can choose another.
 */
export const paceScript = (each) => `(${atPace})(${each});`;
