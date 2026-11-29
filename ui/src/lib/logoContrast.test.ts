import { describe, expect, it } from "vitest";

import { brightnessHistogram, haloOn, logoLegibility, pixelLuminance } from "./logoContrast";

/** Opaque RGBA pixels: `count` of each `[r, g, b]` color. */
function pixels(...colors: [number, [number, number, number]][]) {
  const values: number[] = [];
  for (const [count, [r, g, b]] of colors) {
    for (let i = 0; i < count; i++) values.push(r, g, b, 255);
  }
  return new Uint8ClampedArray(values);
}

/** The default theme's surfaces (what the game page's header fades into). */
const DARK_BG = pixelLuminance(0x17, 0x1a, 0x20);
const LIGHT_BG = pixelLuminance(0xfa, 0xfb, 0xfc);

const legibility = (rgba: Uint8ClampedArray, background: number) =>
  logoLegibility(brightnessHistogram(rgba, 160), background);

describe("brightnessHistogram", () => {
  it("counts only solid pixels, as shares", () => {
    const rgba = new Uint8ClampedArray([255, 255, 255, 255, 0, 0, 0, 255, 0, 0, 0, 40]);
    const histogram = brightnessHistogram(rgba, 160);
    expect(histogram.reduce((sum, share) => sum + share, 0)).toBeCloseTo(1);
    expect(histogram.filter((share) => share > 0)).toEqual([0.5, 0.5]);
  });

  it("is empty without solid pixels", () => {
    expect(brightnessHistogram(new Uint8ClampedArray([255, 255, 255, 10]), 160)).toEqual([]);
  });
});

describe("logoLegibility", () => {
  it("leaves a bright logo alone on a dark page", () => {
    expect(legibility(pixels([100, [240, 230, 200]]), DARK_BG)).toBe("ok");
  });

  it("gives a dark gray logo with a little red a halo on a dark page", () => {
    expect(legibility(pixels([80, [45, 45, 48]], [20, [196, 22, 28]]), DARK_BG)).toBe("halo");
  });

  it("leaves a dark logo with a bright outline alone", () => {
    expect(legibility(pixels([50, [30, 30, 30]], [50, [255, 255, 255]]), DARK_BG)).toBe("ok");
  });

  it("gives a white logo a halo on a light page, and a black one on a dark page", () => {
    expect(legibility(pixels([100, [255, 255, 255]]), LIGHT_BG)).toBe("halo");
    expect(legibility(pixels([100, [0, 0, 0]]), DARK_BG)).toBe("halo");
  });

  it("shows the title as text when the logo is practically the page's color", () => {
    expect(legibility(pixels([100, [0x18, 0x1b, 0x21]]), DARK_BG)).toBe("text");
    expect(legibility(pixels([100, [0xfa, 0xfb, 0xfc]]), LIGHT_BG)).toBe("text");
  });

  it("is fine when the logo could not be measured", () => {
    expect(logoLegibility([], DARK_BG)).toBe("ok");
  });
});

describe("haloOn", () => {
  it("picks the halo from the background's brightness", () => {
    expect(haloOn(DARK_BG)).toBe("dark");
    expect(haloOn(LIGHT_BG)).toBe("light");
  });
});
