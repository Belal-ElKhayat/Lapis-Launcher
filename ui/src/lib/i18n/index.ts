import { en, type Messages } from './en';

/** Current message catalog. Add more languages here later. */
export const t: Messages = en as unknown as Messages;

/**
 * Replace `{name}` placeholders in a message.
 * Example: `fmt(t.library.subtitle, { n: 3 })`
 */
export function fmt(template: string, params: Record<string, string | number>): string {
  return template.replace(/\{(\w+)\}/g, (match, key: string) =>
    key in params ? String(params[key]) : match
  );
}

/** Choose singular or plural form (English). */
export function plural(n: number, one: string, many: string): string {
  return n === 1 ? one : many;
}
