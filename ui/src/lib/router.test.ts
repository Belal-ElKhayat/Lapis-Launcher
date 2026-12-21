import { describe, expect, it } from 'vitest';
import { parseHash, toHash } from './stores/router.svelte';

describe('hash router', () => {
  it('parses top-level routes and defaults to home', () => {
    expect(parseHash('')).toEqual({ name: 'home' });
    expect(parseHash('#/library')).toEqual({ name: 'library' });
    expect(parseHash('#/create')).toEqual({ name: 'create' });
    expect(parseHash('#/accounts')).toEqual({ name: 'accounts' });
    expect(parseHash('#/nonsense')).toEqual({ name: 'home' });
  });

  it('parses instance route with tab', () => {
    expect(parseHash('#/instance/abc-123')).toEqual({ name: 'instance', id: 'abc-123' });
    expect(parseHash('#/instance/abc-123?tab=mods')).toEqual({
      name: 'instance',
      id: 'abc-123',
      tab: 'mods',
    });
    expect(parseHash('#/instance/my%20instance')).toEqual({ name: 'instance', id: 'my instance' });
  });

  it('parses discover and settings params', () => {
    expect(parseHash('#/discover?instance=srv&project=ABC&type=mod')).toEqual({
      name: 'discover',
      instanceId: 'srv',
      project: 'ABC',
      type: 'mod',
    });
    expect(parseHash('#/settings?section=appearance')).toEqual({
      name: 'settings',
      section: 'appearance',
    });
    expect(parseHash('#/settings')).toEqual({ name: 'settings' });
  });

  it('serializes routes to canonical hashes', () => {
    expect(toHash({ name: 'home' })).toBe('#/home');
    expect(toHash({ name: 'instance', id: 'abc', tab: 'logs' })).toBe('#/instance/abc?tab=logs');
    expect(toHash({ name: 'instance', id: 'a b' })).toBe('#/instance/a%20b');
    expect(toHash({ name: 'discover', instanceId: 'srv', type: 'mod' })).toBe(
      '#/discover?instance=srv&type=mod'
    );
    expect(toHash({ name: 'settings', section: 'java' })).toBe('#/settings?section=java');
  });

  it('round-trips routes', () => {
    const routes = [
      { name: 'library' as const },
      { name: 'instance' as const, id: 'srv-1', tab: 'settings' },
      { name: 'discover' as const, instanceId: 'srv-1', project: 'P', type: 'resourcepack' },
      { name: 'settings' as const, section: 'downloads' },
    ];
    for (const route of routes) {
      expect(parseHash(toHash(route))).toEqual(route);
    }
  });
});
