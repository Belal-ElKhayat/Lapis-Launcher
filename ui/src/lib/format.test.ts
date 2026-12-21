import { describe, expect, it } from 'vitest';
import {
  accentFor,
  bannerGradient,
  formatBytes,
  formatCount,
  formatEta,
  formatSpeed,
  hashString,
  hexToRgba,
  initials,
  isHexColor,
  loaderLabel,
  mixHex,
  timeAgo,
} from './format';

describe('format helpers', () => {
  it('formats byte sizes with sensible precision', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(1024)).toBe('1.0 KB');
    expect(formatBytes(15 * 1024 * 1024)).toBe('15.0 MB');
    expect(formatBytes(250 * 1024 * 1024)).toBe('250 MB');
    expect(formatBytes(3.5 * 1024 ** 3)).toBe('3.5 GB');
    expect(formatBytes(-5)).toBe('0 B');
  });

  it('formats speeds and counts', () => {
    expect(formatSpeed(0)).toBe('0 B/s');
    expect(formatSpeed(2048)).toBe('2.0 KB/s');
    expect(formatCount(999)).toBe('999');
    expect(formatCount(1500)).toBe('1.5K');
    expect(formatCount(15000)).toBe('15K');
    expect(formatCount(2_400_000)).toBe('2.4M');
    expect(formatCount(3_000_000_000)).toBe('3.0B');
  });

  it('formats an ETA with the time placeholder filled in', () => {
    expect(formatEta(null)).toBe('');
    expect(formatEta(0)).toBe('');
    expect(formatEta(5)).toBe('5s left');
    expect(formatEta(75)).toBe('1m 15s left');
    expect(formatEta(3700)).toBe('1h 01m left');
    expect(formatEta(5)).not.toContain('{time}');
  });

  it('formats relative time and handles missing dates', () => {
    expect(timeAgo(null)).toBe('Never played');
    expect(timeAgo('not a date')).toBe('Never played');
    expect(timeAgo(new Date().toISOString())).toBe('just now');
    expect(timeAgo(new Date(Date.now() - 5 * 60000).toISOString())).toBe('5 min ago');
    expect(timeAgo(new Date(Date.now() - 3 * 3600000).toISOString())).toBe('3 h ago');
  });

  it('mixes hex colors and validates hex input', () => {
    expect(mixHex('#000000', '#ffffff', 0)).toBe('#000000');
    expect(mixHex('#000000', '#ffffff', 1)).toBe('#ffffff');
    expect(mixHex('#000000', '#ffffff', 0.5)).toBe('#808080');
    expect(mixHex('#ff0000', '#0000ff', 0.5)).toBe('#800080');
    expect(hexToRgba('#3d6bff', 0.5)).toBe('rgba(61, 107, 255, 0.5)');
    expect(isHexColor('#3d6bff')).toBe(true);
    expect(isHexColor('#xyz')).toBe(false);
  });

  it('derives a stable accent color per instance', () => {
    const a = accentFor({ name: 'Survival', accent: null });
    const b = accentFor({ name: 'Survival', accent: null });
    expect(a).toBe(b);
    expect(a).toMatch(/^#[0-9a-f]{6}$/);
    expect(accentFor({ name: 'Survival', accent: '#ff0000' })).toBe('#ff0000');
    expect(hashString('abc')).toBe(hashString('abc'));
    expect(hashString('abc')).not.toBe(hashString('abd'));
  });

  it('builds gradient strings', () => {
    expect(bannerGradient('#3d6bff')).toContain('linear-gradient(135deg');
    expect(bannerGradient('#3d6bff', false)).toContain('linear-gradient(135deg');
  });

  it('labels loaders and computes initials', () => {
    expect(loaderLabel('fabric')).toBe('Fabric');
    expect(loaderLabel('neoforge')).toBe('NeoForge');
    expect(loaderLabel('unknown-loader')).toBe('unknown-loader');
    expect(initials('Survival World')).toBe('SW');
    expect(initials('modded')).toBe('MO');
    expect(initials('  ')).toBe('?');
  });
});
