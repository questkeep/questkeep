/**
 * Whether a game's logo reads on the page behind it. The logo's pixels are counted by brightness
 * once (when it is measured, see logoFrame.ts); the page's background color can change with the
 * theme, so the decision is made against the current one each time.
 */

/**
 * Buckets of the brightness histogram. They are even steps of log(L + 0.05) (L = relative
 * luminance), so every bucket spans the same contrast ratio (about 1.012, fine enough for the
 * thresholds below).
 */
export const BRIGHTNESS_BUCKETS = 256;
const LOG_MIN = Math.log(0.05);
const LOG_MAX = Math.log(1.05);

/** A logo pixel of contrast below this to the background counts as hard to see (WCAG 3:1). */
const LOW_CONTRAST = 3;
/** Share of the logo below {@link LOW_CONTRAST} from which it gets a halo. */
const HALO_SHARE = 0.6;
/**
 * A logo pixel of contrast below this is practically the background's own color. Lower than
 * white on the light theme's surface (1.03) and black on the dark one's (1.2): those read well
 * with a halo (the shape shows as embossed).
 */
const INVISIBLE_CONTRAST = 1.02;
/** Share of the logo below {@link INVISIBLE_CONTRAST} from which the title shows as text. */
const TEXT_SHARE = 0.95;
/** Backgrounds darker than this get a light halo, lighter ones a dark one (where both contrast equally). */
const DARK_BACKGROUND = 0.179;

/** A 0..255 sRGB channel as a linear 0..1 one. */
function linear(channel: number): number {
  const v = channel / 255;
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
}

/** WCAG relative luminance of 0..255 sRGB channels. */
export function pixelLuminance(r: number, g: number, b: number): number {
  return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
}

function bucketOf(luminance: number): number {
  const position = (Math.log(luminance + 0.05) - LOG_MIN) / (LOG_MAX - LOG_MIN);
  return Math.min(BRIGHTNESS_BUCKETS - 1, Math.max(0, Math.floor(position * BRIGHTNESS_BUCKETS)));
}

/** The luminance in the middle of a bucket. */
function luminanceOf(bucket: number): number {
  return Math.exp(LOG_MIN + ((bucket + 0.5) / BRIGHTNESS_BUCKETS) * (LOG_MAX - LOG_MIN)) - 0.05;
}

/**
 * Shares (summing to 1) of the pixels with alpha of at least `minAlpha` per brightness bucket;
 * empty when there are none.
 */
export function brightnessHistogram(rgba: ArrayLike<number>, minAlpha: number): number[] {
  const counts = Array.from({ length: BRIGHTNESS_BUCKETS }, () => 0);
  let total = 0;
  for (let i = 0; i + 3 < rgba.length; i += 4) {
    if ((rgba[i + 3] ?? 0) < minAlpha) continue;
    const bucket = bucketOf(pixelLuminance(rgba[i] ?? 0, rgba[i + 1] ?? 0, rgba[i + 2] ?? 0));
    counts[bucket] = (counts[bucket] ?? 0) + 1;
    total++;
  }
  return total === 0 ? [] : counts.map((count) => count / total);
}

/** How the logo is shown: as it is, with a halo in the contrasting color, or as title text. */
export type LogoLegibility = "ok" | "halo" | "text";

/** What the logo with this histogram needs on a background of this luminance. */
export function logoLegibility(histogram: number[], backgroundLuminance: number): LogoLegibility {
  let low = 0;
  let invisible = 0;
  histogram.forEach((share, bucket) => {
    const a = luminanceOf(bucket) + 0.05;
    const b = backgroundLuminance + 0.05;
    const contrast = Math.max(a, b) / Math.min(a, b);
    if (contrast < LOW_CONTRAST) low += share;
    if (contrast < INVISIBLE_CONTRAST) invisible += share;
  });
  if (invisible >= TEXT_SHARE) return "text";
  return low >= HALO_SHARE ? "halo" : "ok";
}

/** Which halo the logo gets: a light one on a dark background, a dark one on a light background. */
export function haloOn(backgroundLuminance: number): "dark" | "light" {
  return backgroundLuminance < DARK_BACKGROUND ? "dark" : "light";
}

/**
 * The luminance of a CSS color (any syntax the webview knows), painted on black; null where it
 * cannot be read (no canvas, as in tests).
 */
export function cssColorLuminance(color: string): number | null {
  if (!color.trim()) return null;
  const canvas = document.createElement("canvas");
  canvas.width = 1;
  canvas.height = 1;
  let context: CanvasRenderingContext2D | null = null;
  try {
    context = canvas.getContext("2d", { willReadFrequently: true });
  } catch {
    return null;
  }
  if (!context) return null;
  context.fillStyle = "#000000";
  context.fillRect(0, 0, 1, 1);
  context.fillStyle = color;
  context.fillRect(0, 0, 1, 1);
  const [r = 0, g = 0, b = 0] = context.getImageData(0, 0, 1, 1).data;
  return pixelLuminance(r, g, b);
}
