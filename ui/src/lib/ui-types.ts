import type { Search } from 'lucide-svelte';

/** Type shared by all lucide-svelte icons (they are Svelte 5 function components). */
export type IconComp = typeof Search;

export interface TabItem {
  id: string;
  label: string;
  icon?: IconComp;
  count?: number | null;
}
