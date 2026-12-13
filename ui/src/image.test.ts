import { expect, test } from "vitest";

import { safeImageSrc } from "./image";

test("safeImageSrc accepts png, webp, jpeg, gif and svg data uris", () => {
  for (const uri of [
    "data:image/png;base64,iVBORw0KGgo=",
    "data:image/webp;base64,UklGRg==",
    "data:image/png;base64,ab+/",
    "data:image/jpeg;base64,/9j/4AAQ",
    "data:image/gif;base64,R0lGODlh",
    "data:image/svg+xml;base64,PHN2Zz4=",
  ]) {
    expect(safeImageSrc(uri)).toBe(uri);
  }
});

test("safeImageSrc rejects anything else", () => {
  for (const uri of [
    "https://example.com/x.png",
    "data:image/svg;base64,PHN2Zz4=",
    "data:image/svg+xml,<svg/>",
    "data:image/svg+xml;utf8,%3Csvg%2F%3E",
    "data:image/SVG+XML;base64,PHN2Zz4=",
    "data:image/svg xml;base64,PHN2Zz4=",
    "data:image/jpg;base64,/9j/4AAQ",
    "data:image/GIF;base64,R0lGODlh",
    "data:image/bmp;base64,Qk0=",
    'data:image/gif;base64,R0lG"ODlh',
    "javascript:alert(1)",
    "data:image/png;base64,iVBO Rw0K",
    'data:image/png;base64,iVBO"Rw0K',
    "data:image/png;base64,iVBO)Rw0K",
    "data:image/png;base64,iVBORw0KGgo=\n",
    "data:image/png;base64,",
    "data:image/png,iVBORw0KGgo=",
    "data:image/PNG;base64,iVBORw0KGgo=",
    "data:image/png;base64,iVBORw0KGgo===",
    "",
    null,
    undefined,
  ]) {
    expect(safeImageSrc(uri)).toBeNull();
  }
  // Whatever the backend sent that is not text.
  expect(safeImageSrc(42 as unknown as string)).toBeNull();
});
