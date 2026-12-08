/** A rectangle on the desktop, in Windows' scaled (DIP) pixels. */
export type Bounds = { x: number; y: number; width: number; height: number };

/** Where the window was when it closed: its unmaximized size and place. */
export type Placement = Bounds & { maximized: boolean };

const isBounds = (value: Record<string, unknown>) =>
  ['x', 'y', 'width', 'height'].every((key) =>
    Number.isSafeInteger(value[key]),
  ) &&
  (value.width as number) > 0 &&
  (value.height as number) > 0;

/** Parses window.json; null if it isn't a placement. */
export function parsePlacement(text: string): Placement | null {
  let data: unknown;
  try {
    data = JSON.parse(text);
  } catch {
    return null;
  }
  if (typeof data !== 'object' || data === null) return null;
  const value = data as Record<string, unknown>;
  if (!isBounds(value) || typeof value.maximized !== 'boolean') return null;
  const { x, y, width, height, maximized } = value as Placement;
  return { x, y, width, height, maximized };
}

const overlap = (a: Bounds, b: Bounds) =>
  Math.max(0, Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x)) *
  Math.max(0, Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y));

/**
 * Where to open the window: on the screen it last overlapped most, made to
 * fit that screen's work area and moved inside it, or null to open at the
 * default size when that screen is gone.
 */
export function placeWindow(
  saved: Bounds,
  workAreas: Bounds[],
  min: { width: number; height: number },
): Bounds | null {
  const area = workAreas
    .map((area) => ({ area, shared: overlap(saved, area) }))
    .filter(({ shared }) => shared > 0)
    .sort((a, b) => b.shared - a.shared)[0]?.area;
  if (!area) return null;
  const width = Math.max(min.width, Math.min(saved.width, area.width));
  const height = Math.max(min.height, Math.min(saved.height, area.height));
  const inside = (at: number, size: number, start: number, length: number) =>
    Math.max(start, Math.min(at, start + length - size));
  return {
    x: inside(saved.x, width, area.x, area.width),
    y: inside(saved.y, height, area.y, area.height),
    width,
    height,
  };
}
