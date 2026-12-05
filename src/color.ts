/** The brand navy, used until the user picks another accent. */
export const DEFAULT_ACCENT = '#102440';

/** Dark text used on light accents; matches the default ink. */
export const DARK_TEXT = '#0b1626';

export function isHexColor(value: unknown): value is string {
  return typeof value === 'string' && /^#[0-9a-f]{6}$/i.test(value);
}

/** White or dark text, whichever reads better on the given accent. */
export function textOn(accent: string): string {
  const background = luminance(accent);
  const onWhite = 1.05 / (background + 0.05);
  const onDark = (background + 0.05) / (luminance(DARK_TEXT) + 0.05);
  return onWhite >= onDark ? '#ffffff' : DARK_TEXT;
}

/** How much white a text surface's sheen can add under its label. */
export const SHEEN = 0.22;

/**
 * The accent adjusted for surfaces that carry text: darkened under white
 * text, lightened under dark text, until the label reaches WCAG AA (4.5:1)
 * even where the sheen lightens it.
 */
export function accentSurface(accent: string): {
  surface: string;
  text: string;
} {
  const text = textOn(accent);
  const towards = text === DARK_TEXT ? '#ffffff' : '#000000';
  for (let step = 0; step <= 50; step++) {
    const surface = mix(accent, towards, step / 50);
    const worst = text === DARK_TEXT ? surface : mix(surface, '#ffffff', SHEEN);
    if (contrast(text, worst) >= 4.5) return { surface, text };
  }
  return { surface: towards === '#000000' ? '#000000' : '#ffffff', text };
}

export function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/** Linear sRGB mix of two #rrggbb colors; amount 0 is a, 1 is b. */
export function mix(a: string, b: string, amount: number): string {
  const channel = (hex: string, i: number) => parseInt(hex.slice(i, i + 2), 16);
  return (
    '#' +
    [1, 3, 5]
      .map((i) =>
        Math.round(channel(a, i) + (channel(b, i) - channel(a, i)) * amount)
          .toString(16)
          .padStart(2, '0'),
      )
      .join('')
  );
}

/** WCAG relative luminance of a #rrggbb color. */
function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/**
 * An icon's main color from its BGRA pixels: the most common hue among its
 * colored pixels, averaged, so a red mark on white reads as red, not pink,
 * and red beside blue isn't mixed to purple. An icon with little color gives
 * its plain average, a gray. Null when no pixel is opaque.
 */
export function mainColor(bgra: Uint8Array): string | null {
  const HUES = 12;
  const sums = Array.from({ length: HUES + 1 }, () => [0, 0, 0, 0]);
  let opaque = 0;
  for (let at = 0; at + 3 < bgra.length; at += 4) {
    // Edge pixels blend into whatever is behind the icon.
    if (bgra[at + 3] < 230) continue;
    const [b, g, r] = [bgra[at], bgra[at + 1], bgra[at + 2]];
    const max = Math.max(r, g, b);
    const chroma = max - Math.min(r, g, b);
    opaque++;
    const plain = sums[HUES];
    plain[0] += r;
    plain[1] += g;
    plain[2] += b;
    plain[3] += 1;
    if (chroma < 40) continue;
    const hue =
      max === r
        ? ((g - b) / chroma + 6) % 6
        : max === g
          ? (b - r) / chroma + 2
          : (r - g) / chroma + 4;
    const bucket = sums[Math.floor((hue / 6) * HUES) % HUES];
    bucket[0] += r * chroma;
    bucket[1] += g * chroma;
    bucket[2] += b * chroma;
    bucket[3] += chroma;
  }
  if (!opaque) return null;
  const hues = sums.slice(0, HUES);
  const top = hues.reduce((a, b) => (b[3] > a[3] ? b : a));
  // Under a twentieth of the icon in full color: call it gray.
  const [r, g, b, weight] = top[3] >= opaque * 255 * 0.05 ? top : sums[HUES];
  return (
    '#' +
    [r, g, b]
      .map((sum) =>
        Math.round(sum / weight)
          .toString(16)
          .padStart(2, '0'),
      )
      .join('')
  );
}
