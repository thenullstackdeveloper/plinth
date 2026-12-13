import { expect, test } from "vitest";

import { safeImageSrc, stillImages } from "./image";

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

const GIF = "data:image/gif;base64,R0lGODlh";
const STILL = "data:image/png;base64,iVBORw0KGgo=";
const PNG = "data:image/png;base64,ab+/";

test("stillImages with reduced motion paints the first frame of each image that has one", () => {
  const images = { t1i0: GIF, "t1i0-still": STILL, t1i1: PNG };
  expect(stillImages(images, true)).toEqual({ t1i0: STILL, "t1i0-still": STILL, t1i1: PNG });
  // The map of the store is left as it was.
  expect(images.t1i0).toBe(GIF);
  // A `-still` with no image of its own adds none.
  expect(stillImages({ "t1i2-still": STILL }, true)).toEqual({ "t1i2-still": STILL });
});

test("stillImages without reduced motion gives the map as it is", () => {
  const images = { t1i0: GIF, "t1i0-still": STILL, t1i1: PNG };
  expect(stillImages(images, false)).toBe(images);
});
