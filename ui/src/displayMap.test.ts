import { expect, test } from "vitest";

import type { Display } from "./adapters/panelApi";
import { layOut } from "./displayMap";

type Place = ReturnType<typeof layOut>["places"][number];

/** The room the map has in these tests. */
const box = { width: 400, height: 300 };

/** The gap between two displays that touch, in pixels. */
const GAP = 4;

/** How far a drawn edge may be from its exact scale: the gap, and a pixel of rounding on each side. */
const SLACK = GAP + 2;

/** The display `DISPLAY<n>` of `width` × `height` with its corner at `x`, `y`. */
function display(n: number, x: number, y: number, width: number, height: number, primary = false): Display {
  return { id: `\\\\.\\DISPLAY${n}`, name: `DISPLAY${n}`, x, y, width, height, scale: 1, primary };
}

const right = (place: Place) => place.left + place.width;
const bottom = (place: Place) => place.top + place.height;

/** `actual` is `expected`, give or take `SLACK`. */
function expectNear(actual: number, expected: number, what: string) {
  expect(Math.abs(actual - expected), `${what}: ${actual}, not about ${expected}`).toBeLessThanOrEqual(SLACK);
}

/** Every place is inside the height the map takes, and that inside the box. */
function expectInside({ height, places }: ReturnType<typeof layOut>, room = box) {
  expect(height).toBeLessThanOrEqual(room.height);
  for (const place of places) {
    expect(place.left).toBeGreaterThanOrEqual(0);
    expect(place.top).toBeGreaterThanOrEqual(0);
    expect(right(place)).toBeLessThanOrEqual(room.width);
    expect(bottom(place)).toBeLessThanOrEqual(height);
  }
}

/** Each place has the size of its display at `scale`, so none is stretched. */
function expectScaled(displays: Display[], places: Place[], scale: number) {
  expect(places).toHaveLength(displays.length);
  displays.forEach(({ name, width, height }, index) => {
    expectNear(places[index].width, width * scale, `the width of ${name}`);
    expectNear(places[index].height, height * scale, `the height of ${name}`);
  });
}

/** No two places share a point. */
function expectApart(places: Place[]) {
  places.forEach((a, i) =>
    places.slice(i + 1).forEach((b, j) => {
      const apart = right(a) <= b.left || right(b) <= a.left || bottom(a) <= b.top || bottom(b) <= a.top;
      expect(apart, `places ${i} and ${i + 1 + j} overlap`).toBe(true);
    }),
  );
}

test("without displays there is nothing to draw", () => {
  expect(layOut([], box)).toEqual({ height: 0, places: [] });
});

test("one display fills the width and keeps its shape", () => {
  const displays = [display(1, 0, 0, 1920, 1080, true)];
  const map = layOut(displays, box);
  expectInside(map);
  expectScaled(displays, map.places, 400 / 1920);
  // The map is only as high as what it draws: 225, not the 300 it may take.
  expectNear(map.height, 225, "the height of the map");
});

test("a map limited by its height is centred in the width", () => {
  const displays = [display(1, 0, 0, 1080, 1920, true)];
  const map = layOut(displays, box);
  expectInside(map);
  expectScaled(displays, map.places, 300 / 1920);
  const [place] = map.places;
  expect(Math.abs(place.left - (box.width - right(place)))).toBeLessThanOrEqual(2);
});

test("two displays side by side leave a gap between them", () => {
  const displays = [display(1, 0, 0, 1920, 1080, true), display(2, 1920, 0, 2560, 1440)];
  const map = layOut(displays, box);
  expectInside(map);
  expectScaled(displays, map.places, 400 / 4480);
  const [first, second] = map.places;
  // One pixel of rounding.
  expect(Math.abs(second.left - right(first) - GAP)).toBeLessThanOrEqual(1);
  // Their tops are level, as in Windows.
  expect(Math.abs(first.top - second.top)).toBeLessThanOrEqual(1);
});

test("a display to the left keeps its side whatever the order of the list", () => {
  const map = layOut([display(1, 0, 0, 1920, 1080, true), display(2, -1920, 0, 1920, 1080)], box);
  expectInside(map);
  const [main, left] = map.places;
  expect(right(left)).toBeLessThan(main.left);
});

test("a display above the main one, with negative coordinates, is drawn above it", () => {
  const displays = [display(1, 0, 0, 1920, 1080, true), display(6, 0, -1080, 1920, 1080)];
  const map = layOut(displays, box);
  expectInside(map);
  expectScaled(displays, map.places, 300 / 2160);
  const [main, above] = map.places;
  expect(Math.abs(main.top - bottom(above) - GAP)).toBeLessThanOrEqual(1);
  expect(Math.abs(main.left - above.left)).toBeLessThanOrEqual(1);
});

test("a wide display with one above and a touch screen under it keep their places", () => {
  const displays = [
    display(1, 0, 0, 5120, 1440, true),
    display(6, 0, -1080, 1920, 1080),
    display(2, 1528, 1440, 1920, 480),
  ];
  const map = layOut(displays, box);
  const scale = 400 / 5120;
  expectInside(map);
  expectScaled(displays, map.places, scale);
  expectApart(map.places);
  const [main, above, touch] = map.places;
  // From top to bottom, in the order of the desk and not of the list.
  expect(bottom(above)).toBeLessThanOrEqual(main.top);
  expect(bottom(main)).toBeLessThanOrEqual(touch.top);
  // The touch screen is not at the left edge: it starts 1528 px in.
  expectNear(touch.left - main.left, 1528 * scale, "where the touch screen starts");
  expectNear(map.height, 3000 * scale, "the height of the map");
});

test("a display too small to press is drawn larger", () => {
  // At this scale it would be about 8 × 5.
  const map = layOut([display(1, 0, 0, 5120, 1440, true), display(2, 5120, 0, 100, 60)], box);
  const [main, tiny] = map.places;
  expect(tiny.width).toBeGreaterThanOrEqual(24);
  expect(tiny.height).toBeGreaterThanOrEqual(24);
  expectInside(map);
  // The one that is large enough keeps its shape.
  expect(main.width / main.height).toBeGreaterThan(3);
});
