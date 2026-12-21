<script lang="ts">
  import { marked } from 'marked';
  import DOMPurify from 'dompurify';
  import { openExternal } from '../api/instances';
  import { IS_MOCK } from '../api/ipc';

  let { source, className = '' }: { source: string; className?: string } = $props();

  const html = $derived.by(() => {
    const raw = marked.parse(source ?? '', { async: false, gfm: true, breaks: false }) as string;
    return DOMPurify.sanitize(raw, {
      USE_PROFILES: { html: true },
      ADD_ATTR: ['target', 'rel'],
    });
  });

  let container = $state<HTMLDivElement | null>(null);

  // Open external links through the Tauri allow-list. Attaching the handler to
  // the links themselves keeps the rendered markdown free of click wrappers,
  // and links stay keyboard accessible for free.
  $effect(() => {
    void html; // re-bind whenever the rendered markdown changes
    const root = container;
    if (!root) return;
    const cleanups: Array<() => void> = [];
    for (const link of root.querySelectorAll<HTMLAnchorElement>('a[href]')) {
      const onClick = (e: MouseEvent) => {
        const href = link.getAttribute('href') ?? '';
        if (!/^https?:\/\//i.test(href)) return;
        e.preventDefault();
        if (IS_MOCK) return;
        void openExternal(href).catch(() => {
          /* ignore: not in the allow-list */
        });
      };
      link.addEventListener('click', onClick);
      cleanups.push(() => link.removeEventListener('click', onClick));
    }
    return () => cleanups.forEach((fn) => fn());
  });
</script>

<div class="markdown {className}" bind:this={container}>
  {@html html}
</div>

<style>
  .markdown {
    font-size: 13.5px;
    line-height: 1.65;
    color: var(--text-2);
    overflow-wrap: anywhere;
  }
  .markdown :global(h1),
  .markdown :global(h2),
  .markdown :global(h3) {
    color: var(--text);
    margin: 1.35em 0 0.55em;
    font-family: var(--font-display);
  }
  .markdown :global(h1) {
    font-size: 20px;
  }
  .markdown :global(h2) {
    font-size: 16px;
  }
  .markdown :global(h3) {
    font-size: 14px;
  }
  .markdown :global(> :first-child) {
    margin-top: 0;
  }
  .markdown :global(p) {
    margin: 0.65em 0;
  }
  .markdown :global(a) {
    color: var(--accent-2);
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .markdown :global(ul),
  .markdown :global(ol) {
    padding-left: 1.3em;
    margin: 0.6em 0;
  }
  .markdown :global(li) {
    margin: 0.25em 0;
  }
  .markdown :global(code) {
    font-family: ui-monospace, 'Cascadia Code', 'JetBrains Mono', Consolas, monospace;
    font-size: 0.9em;
    background: var(--surface-2);
    padding: 0.12em 0.4em;
    border-radius: 5px;
    color: var(--text);
  }
  .markdown :global(pre) {
    background: var(--surface-inset);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 12px 14px;
    overflow-x: auto;
  }
  .markdown :global(pre code) {
    background: none;
    padding: 0;
  }
  .markdown :global(blockquote) {
    margin: 0.8em 0;
    padding: 8px 14px;
    border-left: 3px solid var(--gold);
    background: var(--gold-soft);
    border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
    color: var(--text-2);
  }
  .markdown :global(table) {
    width: 100%;
    border-collapse: collapse;
    margin: 0.8em 0;
    font-size: 13px;
  }
  .markdown :global(th),
  .markdown :global(td) {
    text-align: left;
    padding: 7px 10px;
    border-bottom: 1px solid var(--border);
  }
  .markdown :global(th) {
    color: var(--text);
    font-weight: 600;
  }
  .markdown :global(img) {
    max-width: 100%;
    border-radius: var(--radius-sm);
  }
  .markdown :global(hr) {
    border: 0;
    height: 1px;
    background: var(--border);
    margin: 1.2em 0;
  }
  .markdown :global(strong) {
    color: var(--text);
    font-weight: 600;
  }
</style>
