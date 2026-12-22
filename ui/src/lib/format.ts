import { fmt, plural, t } from './i18n/index';
import type { LoaderKind } from './api/types';

export function formatBytes(bytes: number, digits = 1): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.min(units.length - 1, Math.floor(Math.log(bytes) / Math.log(1024)));
  const value = bytes / Math.pow(1024, i);
  return `${value.toFixed(i === 0 ? 0 : value >= 100 ? 0 : digits)} ${units[i]}`;
}

export function formatSpeed(bytesPerSec: number): string {
  if (!Number.isFinite(bytesPerSec) || bytesPerSec <= 0) return '0 B/s';
  return `${formatBytes(bytesPerSec)}/s`;
}

export function formatEta(secs: number | null | undefined): string {
  if (secs == null || !Number.isFinite(secs) || secs <= 0) return '';
  const s = Math.round(secs);
  let time: string;
  if (s < 60) {
    time = `${s}s`;
  } else {
    const m = Math.floor(s / 60);
    const rem = s % 60;
    time =
      m < 60
        ? `${m}m ${rem.toString().padStart(2, '0')}s`
        : `${Math.floor(m / 60)}h ${(m % 60).toString().padStart(2, '0')}m`;
  }
  return fmt(t.tasks.eta, { time });
}

export function formatPlaytime(secs: number): string {
  if (!secs || secs < 60) return secs > 0 ? `${secs}s` : '—';
  const h = Math.floor(secs / 3600);
  const m = Math.round((secs % 3600) / 60);
  if (h === 0) return `${m} ${t.common.minutes}`;
  return m > 0 ? `${h} ${t.common.hours} ${m} ${t.common.minutes}` : `${h} ${t.common.hours}`;
}

export function timeAgo(isoString: string | null | undefined): string {
  if (!isoString) return t.time.never;
  const then = Date.parse(isoString);
  if (Number.isNaN(then)) return t.time.never;
  const diff = Math.max(0, Date.now() - then);
  const mins = Math.floor(diff / 60000);
  if (mins < 1) return t.time.justNow;
  if (mins < 60) return fmt(t.time.minutesAgo, { n: mins });
  const hours = Math.floor(mins / 60);
  if (hours < 24) return fmt(t.time.hoursAgo, { n: hours });
  const days = Math.floor(hours / 24);
  if (days < 30) return fmt(t.time.daysAgo, { n: days });
  return formatDate(isoString);
}

export function formatDate(isoString: string | null | undefined): string {
  if (!isoString) return '—';
  const d = new Date(isoString);
  if (Number.isNaN(d.getTime())) return '—';
  return d.toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });
}

export function formatDateTime(ms: number | null | undefined): string {
  if (!ms) return '—';
  return new Date(ms).toLocaleString(undefined, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export function formatCount(n: number): string {
  if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(1)}B`;
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 10_000) return `${(n / 1_000).toFixed(0)}K`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return String(n);
}

export function loaderLabel(kind: LoaderKind | string): string {
  const key = kind as LoaderKind;
  return t.loader[key] ?? kind;
}

/** Friendly name for a non-Java edition id; empty for Java. */
export function editionLabel(edition: string | null | undefined): string {
  if (!edition || edition === 'java') return '';
  if (edition === 'horizon') return t.editions.horizon;
  if (edition === 'bedrock') return t.editions.bedrock;
  return edition;
}

/** Badge text for an instance: the edition for Horizon/Bedrock, else the loader. */
export function instanceKindLabel(instance: { edition?: string | null; loader: LoaderKind | string }): string {
  return instance.edition && instance.edition !== 'java'
    ? editionLabel(instance.edition)
    : loaderLabel(instance.loader);
}

export function hashString(input: string): number {
  let h = 2166136261;
  for (let i = 0; i < input.length; i++) {
    h ^= input.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

const ACCENT_PALETTE = [
  '#3d6bff',
  '#7b5cff',
  '#22a5c9',
  '#2fa36b',
  '#d9a13b',
  '#e8663c',
  '#d94f7a',
  '#5b7cfa',
];

export function accentFor(instance: { name: string; accent: string | null }): string {
  if (instance.accent) return instance.accent;
  return ACCENT_PALETTE[hashString(instance.name) % ACCENT_PALETTE.length];
}

export const ACCENT_SWATCHES = ACCENT_PALETTE;

export function isHexColor(value: string): boolean {
  return /^#[0-9a-fA-F]{6}$/.test(value);
}

function hexToRgb(hex: string): [number, number, number] {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return [61, 107, 255];
  const num = parseInt(m[1], 16);
  return [(num >> 16) & 255, (num >> 8) & 255, num & 255];
}

function rgbToHex(r: number, g: number, b: number): string {
  const c = (v: number) =>
    Math.max(0, Math.min(255, Math.round(v)))
      .toString(16)
      .padStart(2, '0');
  return `#${c(r)}${c(g)}${c(b)}`;
}

/** Mix two hex colors: weight 0 → a, weight 1 → b. */
export function mixHex(a: string, b: string, weight: number): string {
  const [r1, g1, b1] = hexToRgb(a);
  const [r2, g2, b2] = hexToRgb(b);
  return rgbToHex(r1 + (r2 - r1) * weight, g1 + (g2 - g1) * weight, b1 + (b2 - b1) * weight);
}

export function hexToRgba(hex: string, alpha: number): string {
  const [r, g, b] = hexToRgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

/** CSS gradient used for instance banners and card art. */
export function bannerGradient(accent: string, dark = true): string {
  const top = mixHex(accent, dark ? '#070b18' : '#ffffff', dark ? 0.55 : 0.62);
  const mid = mixHex(accent, dark ? '#070b18' : '#ffffff', dark ? 0.28 : 0.3);
  return `linear-gradient(135deg, ${top} 0%, ${accent} 52%, ${mid} 100%)`;
}

/** Soft radial glow background for hero cards. */
export function heroGlow(accent: string): string {
  return `radial-gradient(520px 320px at 82% -10%, ${hexToRgba(accent, 0.5)}, transparent 70%), radial-gradient(380px 280px at 8% 115%, ${hexToRgba(accent, 0.28)}, transparent 70%)`;
}

export function itemIconGradient(seed: string, color?: number | null): string {
  const hue = ((hashString(seed) % 360) + 360) % 360;
  if (color != null) {
    const hex = `#${(color & 0xffffff).toString(16).padStart(6, '0')}`;
    return `linear-gradient(140deg, ${mixHex(hex, '#ffffff', 0.18)}, ${mixHex(hex, '#000000', 0.35)})`;
  }
  return `linear-gradient(140deg, hsl(${hue} 62% 56%), hsl(${(hue + 40) % 360} 58% 36%))`;
}

export function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return '?';
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return (parts[0][0] + parts[1][0]).toUpperCase();
}

export function errorMessage(e: unknown): string {
  if (e && typeof e === 'object' && 'message' in e)
    return String((e as { message: unknown }).message);
  return String(e);
}

export function errorDetails(e: unknown): string {
  if (e instanceof Error) return `${e.name}: ${e.message}\n${e.stack ?? ''}`;
  try {
    return JSON.stringify(e, null, 2);
  } catch {
    return String(e);
  }
}

export { fmt, plural };
