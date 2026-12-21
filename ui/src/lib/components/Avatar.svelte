<script lang="ts">
  import type { Account } from '../api/types';
  import { mixHex } from '../format';

  let {
    account,
    size = 36,
    className = '',
  }: { account: Account | null | undefined; size?: number; className?: string } = $props();

  const initial = $derived((account?.username ?? '?').trim().charAt(0).toUpperCase() || '?');
  const gradient = $derived.by(() => {
    if (!account) return 'linear-gradient(140deg, #3d6bff, #16308f)';
    if (account.kind === 'offline') {
      return `linear-gradient(140deg, ${mixHex('#b98a3e', '#ffffff', 0.15)}, #5c3f17)`;
    }
    return 'linear-gradient(140deg, #5b86ff 0%, #2a54e8 55%, #14297a 100%)';
  });
</script>

<span
  class="avatar {className} {account?.kind === 'offline' ? 'avatar-offline' : 'avatar-ms'}"
  style="width:{size}px;height:{size}px;font-size:{Math.round(size * 0.42)}px"
  aria-hidden="true"
>
  {#if account?.skinUrl}
    <img
      src={account.skinUrl}
      alt=""
      draggable="false"
      style="width:{size * 8}px;height:{size * 8}px;left:{-size}px;top:{-size}px"
    />
  {:else}
    <span class="avatar-fallback" style="background:{gradient}">{initial}</span>
  {/if}
</span>

<style>
  .avatar {
    position: relative;
    display: inline-block;
    flex: none;
    border-radius: 30%;
    overflow: hidden;
    box-shadow:
      0 0 0 1px var(--border-strong),
      0 4px 12px -4px rgba(0, 0, 0, 0.45);
    background: var(--surface-2);
  }
  .avatar img {
    position: absolute;
    image-rendering: pixelated;
    user-select: none;
  }
  .avatar-fallback {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    font-family: var(--font-display);
    font-weight: 700;
    color: #fff;
    letter-spacing: 0;
  }
  .avatar-offline .avatar-fallback {
    color: #fff7e6;
  }
</style>
