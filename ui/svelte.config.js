import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

// Runes mode is used by all app components explicitly ($state/$props/$derived/...).
// We do not force `runes: true` globally because some dependencies (lucide-svelte)
// still ship legacy-syntax components that Svelte compiles in auto mode.
export default {
  preprocess: vitePreprocess(),
  compilerOptions: {
    runes: undefined,
  },
};
