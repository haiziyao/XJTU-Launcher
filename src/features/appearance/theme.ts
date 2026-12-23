// Theme colours are derived from a single accent value so the sidebar highlight
// and every accent-tinted label stay in step. A later plugin theme can replace
// `applyAccent` without touching component styles.

export interface AccentPreset {
  name: string;
  value: string;
}

export const DEFAULT_ACCENT = '#1f6fe5';

export const ACCENT_PRESETS: AccentPreset[] = [
  { name: '经典蓝', value: DEFAULT_ACCENT },
  { name: '青碧', value: '#0f8f86' },
  { name: '松绿', value: '#2c8653' },
  { name: '紫罗兰', value: '#7a5af8' },
  { name: '琥珀', value: '#c2740b' },
  { name: '玫红', value: '#c93a6b' },
];

// Configs written before the picker existed stored colour names.
const LEGACY_ACCENTS: Record<string, string> = {
  blue: DEFAULT_ACCENT,
  sage: '#2c8653',
  violet: '#7a5af8',
  amber: '#c2740b',
};

const HEX = /^#[0-9a-f]{6}$/i;
type Rgb = [number, number, number];

export function normalizeAccent(value: unknown): string {
  if (typeof value !== 'string') return DEFAULT_ACCENT;
  if (LEGACY_ACCENTS[value]) return LEGACY_ACCENTS[value];
  return HEX.test(value) ? value.toLowerCase() : DEFAULT_ACCENT;
}

function parse(color: string): Rgb {
  return [1, 3, 5].map((start) => parseInt(color.slice(start, start + 2), 16)) as Rgb;
}

function toHex(rgb: Rgb): string {
  return `#${rgb.map((v) => Math.round(v).toString(16).padStart(2, '0')).join('')}`;
}

function mix(from: string, to: string, amount: number): string {
  const a = parse(from);
  const b = parse(to);
  const t = Math.max(0, Math.min(1, amount));
  return toHex([0, 1, 2].map((i) => a[i] + (b[i] - a[i]) * t) as Rgb);
}

function channel(value: number): number {
  const c = value / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
}

function luminance(color: string): number {
  const [r, g, b] = parse(color).map(channel) as Rgb;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a: string, b: string): number {
  const values = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (values[0] + 0.05) / (values[1] + 0.05);
}

function rgba(color: string, alpha: number): string {
  const [r, g, b] = parse(color);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

// Muted text keeps the neutral greys' hierarchy but picks up a little of the
// accent's hue, so it still reads where a wallpaper shows through the page.
const MUTED_BASE = '#4a505a';
const FAINT_BASE = '#6f7681';

/** Darkens `color` towards black until it reaches the required contrast. */
function ensureContrast(color: string, background: string, target: number): string {
  let candidate = color;
  for (let step = 1; step <= 32; step += 1) {
    if (contrast(candidate, background) >= target) return candidate;
    candidate = mix(color, '#000000', step * 0.04);
  }
  return candidate;
}

/** Darkens the accent just enough to read as text on the given background. */
export function readableAccent(accent: string, background = '#ffffff'): string {
  return ensureContrast(accent, background, 4.5);
}

/** Text colour for content set directly on an accent fill. */
export function onAccent(accent: string): string {
  const ink = '#1f2329';
  return contrast('#ffffff', accent) >= contrast(ink, accent) ? '#ffffff' : ink;
}

export function accentTokens(value: unknown): Record<string, string> {
  const accent = normalizeAccent(value);
  const highlight = mix(accent, '#ffffff', 0.85);
  const text = readableAccent(accent, highlight);
  return {
    '--accent': accent,
    '--accent-hover': mix(accent, '#000000', 0.12),
    '--accent-pressed': mix(accent, '#000000', 0.22),
    '--accent-soft': mix(accent, '#ffffff', 0.91),
    '--accent-text': text,
    '--accent-contrast': onAccent(accent),
    '--accent-tint': rgba(accent, 0.13),
    '--accent-outline': rgba(accent, 0.35),
    '--accent-wash': rgba(accent, 0.07),
    '--nav-active': highlight,
    '--nav-active-text': text,
    '--text-secondary': ensureContrast(mix(MUTED_BASE, accent, 0.18), '#ffffff', 7),
    '--text-tertiary': ensureContrast(mix(FAINT_BASE, accent, 0.2), '#ffffff', 5),
    '--focus-ring': `0 0 0 3px ${rgba(accent, 0.22)}`,
  };
}

export function applyAccent(value: unknown): void {
  const style = document.documentElement.style;
  for (const [name, token] of Object.entries(accentTokens(value))) style.setProperty(name, token);
}

/**
 * Wallpaper display presets. A preset is a whole set of values, never a single
 * number: the white veil over the picture, the panel fill and the frosted
 * controls move together so every preset keeps its text readable. Only the
 * panel opacity is user-editable; the veil stays inside the preset.
 */
export type WallpaperDisplay = 'clear' | 'balanced' | 'vivid';

export interface WallpaperMode {
  id: WallpaperDisplay;
  label: string;
  hint: string;
  /** Default panel opacity, percent. */
  panel: number;
  /** White veil over the wallpaper: [top, bottom] of the gradient, percent. */
  scrim: [number, number];
}

export const WALLPAPER_MODES: WallpaperMode[] = [
  { id: 'clear', label: '清晰', hint: '壁纸更淡，文字最稳', panel: 92, scrim: [48, 62] },
  { id: 'balanced', label: '均衡', hint: '默认，壁纸隐约可见', panel: 72, scrim: [20, 38] },
  { id: 'vivid', label: '透亮', hint: '壁纸更明显，面板更透', panel: 52, scrim: [8, 16] },
];

export function normalizeWallpaperDisplay(value: unknown): WallpaperDisplay {
  const id = typeof value === 'string' ? value : '';
  return (WALLPAPER_MODES.find((mode) => mode.id === id)?.id ?? 'balanced') as WallpaperDisplay;
}

export function wallpaperMode(value: unknown): WallpaperMode {
  const id = normalizeWallpaperDisplay(value);
  return WALLPAPER_MODES.find((mode) => mode.id === id) as WallpaperMode;
}

/** The panel opacity to use for a preset, clamped to what the slider allows. */
export function wallpaperPanelOpacity(
  panels: Record<string, number> | undefined,
  mode: WallpaperMode,
): number {
  const raw = panels?.[mode.id];
  const value = typeof raw === 'number' && Number.isFinite(raw) ? raw : mode.panel;
  return Math.min(100, Math.max(40, Math.round(value)));
}

function clamp(value: number, low: number, high: number): number {
  return Math.min(high, Math.max(low, value));
}

export type WallpaperTextTone = 'auto' | 'dark' | 'light';
export type WallpaperTextBackdrop = 'auto' | 'feather' | 'plate';

export const WALLPAPER_TEXT_TONES: { id: WallpaperTextTone; label: string; hint: string }[] = [
  { id: 'auto', label: '自动', hint: '按壁纸明暗自动切换' },
  { id: 'dark', label: '深色字', hint: '适合浅色壁纸' },
  { id: 'light', label: '浅色字', hint: '适合深色壁纸' },
];

export const WALLPAPER_TEXT_BACKDROPS: {
  id: WallpaperTextBackdrop;
  label: string;
  hint: string;
}[] = [
  { id: 'auto', label: '自动', hint: '普通图柔光，高反差花图自动加底托' },
  { id: 'feather', label: '柔光羽化', hint: '顶部无边框自然渐变过渡' },
  { id: 'plate', label: '磨砂底托', hint: '标题、标签与分组加轻毛玻璃底' },
];

export function normalizeWallpaperTextTone(value: unknown): WallpaperTextTone {
  return value === 'dark' || value === 'light' || value === 'auto' ? value : 'auto';
}

export function normalizeWallpaperTextBackdrop(value: unknown): WallpaperTextBackdrop {
  return value === 'feather' || value === 'plate' || value === 'auto' ? value : 'auto';
}

export interface WallpaperSample {
  avgLum: number;
  topLum: number;
  topStd: number;
  isDark: boolean;
  isBusy: boolean;
}

export interface WallpaperSurface {
  isDark: boolean;
  isBusy: boolean;
  backdrop: 'feather' | 'plate';
}

/**
 * Pure RGBA pixel analyzer (run on a 32x32 downscaled wallpaper buffer).
 * Focuses on the top 40% where PageHeader / PageTabs / Home Hero sit.
 */
export function analyzeWallpaperPixels(
  data: ArrayLike<number>,
  width: number,
  height: number,
): WallpaperSample {
  if (width <= 0 || height <= 0 || data.length < width * height * 4) {
    return { avgLum: 1, topLum: 1, topStd: 0, isDark: false, isBusy: false };
  }
  const topRows = Math.max(1, Math.round(height * 0.4));
  let allSum = 0;
  let allCount = 0;
  let topSum = 0;
  let topSq = 0;
  let topCount = 0;
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const i = (y * width + x) * 4;
      const lum = (0.2126 * data[i] + 0.7152 * data[i + 1] + 0.0722 * data[i + 2]) / 255;
      allSum += lum;
      allCount += 1;
      if (y < topRows) {
        topSum += lum;
        topSq += lum * lum;
        topCount += 1;
      }
    }
  }
  const avgLum = allSum / allCount;
  const topLum = topSum / topCount;
  const topStd = Math.sqrt(Math.max(0, topSq / topCount - topLum * topLum));
  return {
    avgLum,
    topLum,
    topStd,
    isDark: topLum < 0.54,
    isBusy: topStd > 0.22,
  };
}

/** Sample a wallpaper data URL on a 32x32 offscreen canvas (1–2ms, local only). */
export function sampleWallpaperImage(src: string): Promise<WallpaperSample | null> {
  if (typeof document === 'undefined' || typeof Image === 'undefined' || !src) {
    return Promise.resolve(null);
  }
  return new Promise((resolve) => {
    const img = new Image();
    img.decoding = 'async';
    img.onload = () => {
      try {
        const size = 32;
        const canvas = document.createElement('canvas');
        canvas.width = size;
        canvas.height = size;
        const ctx = canvas.getContext('2d', { willReadFrequently: true });
        if (!ctx) {
          resolve(null);
          return;
        }
        ctx.drawImage(img, 0, 0, size, size);
        const { data } = ctx.getImageData(0, 0, size, size);
        resolve(analyzeWallpaperPixels(data, size, size));
      } catch {
        resolve(null);
      }
    };
    img.onerror = () => resolve(null);
    img.src = src;
  });
}

/** Resolve effective canvas polarity & backdrop style from settings + sample. */
export function resolveWallpaperSurface(
  toneSetting: unknown,
  backdropSetting: unknown,
  sample: WallpaperSample | null,
): WallpaperSurface {
  const tone = normalizeWallpaperTextTone(toneSetting);
  const backdropMode = normalizeWallpaperTextBackdrop(backdropSetting);
  const isDark = tone === 'light' ? true : tone === 'dark' ? false : (sample?.isDark ?? false);
  const isBusy = sample?.isBusy ?? false;
  const backdrop: 'feather' | 'plate' =
    backdropMode === 'plate'
      ? 'plate'
      : backdropMode === 'feather'
        ? 'feather'
        : isBusy
          ? 'plate'
          : 'feather';
  return { isDark, isBusy, backdrop };
}

/**
 * CSS tokens for the wallpaper shell.
 *
 * Text inside cards (`--text*`) always sits on a translucent light panel and
 * stays dark; text rendered directly over the wallpaper (`--canvas-text*`)
 * flips to crisp white on dark wallpapers and deep charcoal on light ones so
 * dark pictures never need a muddy white fog.
 */
export function wallpaperTokens(
  mode: WallpaperMode,
  panelPercent: number,
  accentValue: unknown,
  surface: WallpaperSurface = { isDark: false, isBusy: false, backdrop: 'feather' },
): Record<string, string> {
  const accent = normalizeAccent(accentValue);
  const panel = clamp(panelPercent, 40, 100) / 100;
  const { isDark, isBusy } = surface;

  // Card interior worst-case backdrop: dark veil adds no white lift behind panels.
  const whiteVeil = isDark ? 0 : (mode.scrim[0] + mode.scrim[1]) / 200;
  const worst = panel + whiteVeil * (1 - panel);
  const worstCase = `#${[worst, worst, worst]
    .map((v) =>
      Math.round(v * 255)
        .toString(16)
        .padStart(2, '0'),
    )
    .join('')}`;

  // Dark wallpapers use a subtle deep scrim instead of washing the image grey-white.
  const darkScrimMap: Record<WallpaperDisplay, [number, number]> = {
    clear: [36, 48],
    balanced: [16, 26],
    vivid: [8, 14],
  };
  const [rawTop, rawBottom] = isDark ? darkScrimMap[mode.id] : mode.scrim;
  const busyBoost = isBusy && surface.backdrop === 'feather' ? 10 : 0;
  const scrimTop = clamp(rawTop + busyBoost, 0, 72) / 100;
  const scrimBottom = clamp(rawBottom + Math.round(busyBoost * 0.5), 0, 76) / 100;
  const scrimBase = isDark ? '#0a0f1c' : '#ffffff';

  const featherTop = isDark
    ? clamp(scrimTop + (isBusy ? 0.24 : 0.16), 0.22, 0.62)
    : clamp(scrimTop + (isBusy ? 0.28 : 0.18), 0.26, 0.72);
  const featherMid = Number((featherTop * 0.48).toFixed(3));

  return {
    '--wp-scrim-top': rgba(scrimBase, scrimTop),
    '--wp-scrim-bottom': rgba(scrimBase, scrimBottom),
    '--wp-feather-grad': `linear-gradient(to bottom, ${rgba(scrimBase, featherTop)} 0%, ${rgba(scrimBase, featherMid)} 56%, transparent 100%)`,
    '--wp-plate-bg': isDark ? 'rgba(15, 23, 42, 0.48)' : 'rgba(255, 255, 255, 0.72)',
    '--wp-plate-border': isDark ? 'rgba(255, 255, 255, 0.18)' : 'rgba(255, 255, 255, 0.78)',
    '--canvas-text': isDark ? '#ffffff' : '#14181f',
    '--canvas-text-secondary': isDark ? 'rgba(255, 255, 255, 0.88)' : 'rgba(20, 24, 31, 0.84)',
    '--canvas-text-tertiary': isDark ? 'rgba(255, 255, 255, 0.78)' : 'rgba(20, 24, 31, 0.72)',
    '--canvas-text-shadow': isDark
      ? '0 1px 10px rgba(0, 0, 0, 0.55), 0 1px 2px rgba(0, 0, 0, 0.38)'
      : '0 1px 10px rgba(255, 255, 255, 0.85), 0 0 2px rgba(255, 255, 255, 0.65)',
    '--canvas-border': isDark ? 'rgba(255, 255, 255, 0.22)' : 'rgba(15, 23, 42, 0.12)',
    '--panel': rgba('#ffffff', panel),
    '--control-bg': rgba('#ffffff', clamp(panel - 0.17, 0.35, 1)),
    '--control-bg-subtle': rgba('#ffffff', clamp(panel - 0.32, 0.25, 1)),
    '--sidebar-bg': rgba('#f1f2f4', clamp(panel - 0.12, 0.4, 1)),
    // Never lighter than the plain-page token: first tune for white, then darken
    // further if the translucent panel could sit on a dark picture.
    '--text-secondary': ensureContrast(
      ensureContrast(mix(MUTED_BASE, accent, 0.18), '#ffffff', 7),
      worstCase,
      4.5,
    ),
    '--text-tertiary': ensureContrast(
      ensureContrast(mix(FAINT_BASE, accent, 0.2), '#ffffff', 5),
      worstCase,
      3.5,
    ),
  };
}
