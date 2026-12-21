import { describe, expect, it } from 'vitest';
import { fmt, plural, t } from './index';

describe('i18n helpers', () => {
  it('replaces named placeholders', () => {
    expect(fmt('Hello {name}, you have {n} worlds', { name: 'Alex', n: 3 })).toBe(
      'Hello Alex, you have 3 worlds'
    );
  });

  it('leaves unknown placeholders untouched', () => {
    expect(fmt('Hi {missing}', { known: 1 })).toBe('Hi {missing}');
  });

  it('picks singular and plural forms', () => {
    expect(plural(1, 'mod', 'mods')).toBe('mod');
    expect(plural(0, 'mod', 'mods')).toBe('mods');
    expect(plural(5, 'mod', 'mods')).toBe('mods');
  });

  it('contains the required offline account warnings verbatim', () => {
    expect(t.accounts.warnings.online).toBe("Offline accounts can't join online-mode servers.");
    expect(t.accounts.warnings.identity).toBe(
      'Changing your username creates a new player identity. Your old world data and inventory will not follow.'
    );
    expect(t.accounts.warnings.services).toBe(
      'No skins or capes from Mojang, and no Realms or other online services.'
    );
    expect(t.accounts.warnings.support).toBe('Please support the developers by buying the game.');
  });

  it('contains the required disclaimer verbatim', () => {
    expect(t.footer.disclaimer).toBe(
      'Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.'
    );
  });
});
