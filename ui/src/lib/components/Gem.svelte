<script lang="ts">
  /**
   * The Lapis gem: an original faceted lapis lazuli with golden pyrite flecks.
   * Same artwork as the app icon (src-tauri/icons/gem.svg).
   */
  let {
    size = 48,
    shimmer = false,
    float = false,
    className = '',
  }: { size?: number; shimmer?: boolean; float?: boolean; className?: string } = $props();

  let counter = 0;
  const uid = `gem-${++counter}-${Math.floor(Math.random() * 1e6).toString(36)}`;
</script>

<svg
  xmlns="http://www.w3.org/2000/svg"
  viewBox="0 0 128 128"
  width={size}
  height={size}
  class="gem {className} {float ? 'gem-float' : ''}"
  role="img"
  aria-label="Lapis gem"
>
  <defs>
    <linearGradient id="{uid}-table" x1="0.15" y1="0.1" x2="0.85" y2="0.95">
      <stop offset="0" stop-color="#6d95ff" />
      <stop offset="0.45" stop-color="#3a69f5" />
      <stop offset="1" stop-color="#1a3cb8" />
    </linearGradient>
    <linearGradient id="{uid}-rim" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#9db8ff" stop-opacity="0.55" />
      <stop offset="1" stop-color="#0a1a5c" stop-opacity="0.2" />
    </linearGradient>
    <linearGradient id="{uid}-shine" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0" stop-color="#ffffff" stop-opacity="0" />
      <stop offset="0.5" stop-color="#ffffff" stop-opacity="0.75" />
      <stop offset="1" stop-color="#ffffff" stop-opacity="0" />
    </linearGradient>
    <clipPath id="{uid}-clip">
      <polygon points="62,5 100,18 122,56 108,96 68,123 28,108 6,70 20,26" />
    </clipPath>
  </defs>

  <!-- crown facets -->
  <polygon points="62,5 100,18 78,27 52,30" fill="#4b7bff" />
  <polygon points="100,18 122,56 98,48 78,27" fill="#2a50d0" />
  <polygon points="122,56 108,96 98,76 98,48" fill="#1a3aa8" />
  <polygon points="108,96 68,123 76,98 98,76" fill="#122c88" />
  <polygon points="68,123 28,108 48,94 76,98" fill="#0d2068" />
  <polygon points="28,108 6,70 28,72 48,94" fill="#122c8a" />
  <polygon points="6,70 20,26 26,46 28,72" fill="#1e44b8" />
  <polygon points="20,26 62,5 52,30 26,46" fill="#3a68f2" />

  <!-- table -->
  <polygon points="52,30 78,27 98,48 98,76 76,98 48,94 28,72 26,46" fill="url(#{uid}-table)" />
  <polygon points="52,30 78,27 70,50 44,52" fill="#ffffff" opacity="0.14" />
  <polygon points="98,48 98,76 74,72 70,50" fill="#0a1c6a" opacity="0.22" />
  <polygon points="76,98 48,94 50,72 74,72" fill="#0a1c6a" opacity="0.16" />
  <polygon points="28,72 26,46 44,52 50,72" fill="#ffffff" opacity="0.07" />

  <!-- facet edges -->
  <g fill="none" stroke="#ffffff" stroke-opacity="0.2" stroke-width="1" stroke-linejoin="round">
    <polygon points="62,5 100,18 78,27 52,30" />
    <polygon points="100,18 122,56 98,48 78,27" />
    <polygon points="122,56 108,96 98,76 98,48" />
    <polygon points="108,96 68,123 76,98 98,76" />
    <polygon points="68,123 28,108 48,94 76,98" />
    <polygon points="28,108 6,70 28,72 48,94" />
    <polygon points="6,70 20,26 26,46 28,72" />
    <polygon points="20,26 62,5 52,30 26,46" />
  </g>
  <polygon
    points="52,30 78,27 98,48 98,76 76,98 48,94 28,72 26,46"
    fill="none"
    stroke="#b9ceff"
    stroke-opacity="0.5"
    stroke-width="1.4"
    stroke-linejoin="round"
  />

  <!-- specular streak -->
  <polygon points="38,44 54,33 62,36 42,52" fill="#ffffff" opacity="0.3" />
  <polygon points="66,33 74,31 52,60 46,58" fill="#ffffff" opacity="0.12" />

  <!-- golden flecks -->
  <g>
    <rect x="55" y="42" width="4.2" height="4.2" rx="1" transform="rotate(22 57.1 44.1)" fill="#f6c85c" />
    <rect x="57.2" y="43" width="1.6" height="1.6" rx="0.5" transform="rotate(22 58 43.8)" fill="#fff0bf" />
    <rect x="72" y="39" width="3" height="3" rx="0.8" transform="rotate(-14 73.5 40.5)" fill="#f4c35a" opacity="0.95" />
    <rect x="43" y="58" width="2.4" height="2.4" rx="0.7" transform="rotate(35 44.2 59.2)" fill="#ffe299" opacity="0.9" />
    <rect x="64" y="63" width="4.8" height="4.8" rx="1.1" transform="rotate(30 66.4 65.4)" fill="#f6c85c" />
    <rect x="66.3" y="64.2" width="1.7" height="1.7" rx="0.5" transform="rotate(30 67.15 65.05)" fill="#fff3cc" />
    <rect x="83" y="57" width="2.6" height="2.6" rx="0.7" transform="rotate(-25 84.3 58.3)" fill="#f4c35a" opacity="0.9" />
    <rect x="57" y="79" width="3.2" height="3.2" rx="0.8" transform="rotate(12 58.6 80.6)" fill="#ffd97a" opacity="0.95" />
    <rect x="39" y="77" width="2" height="2" rx="0.6" transform="rotate(40 40 78)" fill="#f4c35a" opacity="0.8" />
    <rect x="86" y="72" width="2" height="2" rx="0.6" transform="rotate(18 87 73)" fill="#ffe299" opacity="0.85" />
    <rect x="82" y="15" width="2.8" height="2.8" rx="0.7" transform="rotate(24 83.4 16.4)" fill="#ffe299" opacity="0.9" />
    <rect x="104" y="40" width="2.2" height="2.2" rx="0.6" transform="rotate(-18 105.1 41.1)" fill="#f4c35a" opacity="0.85" />
    <rect x="110" y="64" width="1.8" height="1.8" rx="0.5" transform="rotate(30 110.9 64.9)" fill="#f6c85c" opacity="0.7" />
    <rect x="97" y="95" width="2.4" height="2.4" rx="0.7" transform="rotate(40 98.2 96.2)" fill="#f4c35a" opacity="0.8" />
    <rect x="68" y="112" width="2.8" height="2.8" rx="0.7" transform="rotate(10 69.4 113.4)" fill="#ffe299" opacity="0.85" />
    <rect x="38" y="103" width="1.9" height="1.9" rx="0.5" transform="rotate(-30 38.95 103.95)" fill="#f4c35a" opacity="0.75" />
    <rect x="14" y="80" width="2.2" height="2.2" rx="0.6" transform="rotate(22 15.1 81.1)" fill="#f6c85c" opacity="0.8" />
    <rect x="13" y="49" width="1.7" height="1.7" rx="0.5" transform="rotate(-12 13.85 49.85)" fill="#ffe299" opacity="0.75" />
    <rect x="33" y="12" width="2" height="2" rx="0.6" transform="rotate(36 34 13)" fill="#f4c35a" opacity="0.8" />
    <rect x="93" y="82" width="1.6" height="1.6" rx="0.5" transform="rotate(20 93.8 82.8)" fill="#ffe299" opacity="0.8" />
  </g>

  <!-- outline -->
  <polygon
    points="62,5 100,18 122,56 108,96 68,123 28,108 6,70 20,26"
    fill="none"
    stroke="#08123a"
    stroke-width="2.4"
    stroke-linejoin="round"
    opacity="0.55"
  />
  <polygon
    points="62,5 100,18 122,56 108,96 68,123 28,108 6,70 20,26"
    fill="none"
    stroke="url(#{uid}-rim)"
    stroke-width="1.6"
    stroke-linejoin="round"
  />

  {#if shimmer}
    <g clip-path="url(#{uid}-clip)" aria-hidden="true">
      <g transform="rotate(18 64 64)">
        <rect class="gem-shine" x="0" y="-30" width="34" height="190" fill="url(#{uid}-shine)" />
      </g>
    </g>
  {/if}
</svg>

<style>
  .gem {
    display: block;
    flex: none;
    overflow: visible;
    filter: drop-shadow(0 6px 18px rgba(30, 64, 220, 0.35));
  }
  .gem-float {
    animation: gem-float 5.5s ease-in-out infinite;
  }
  .gem-shine {
    animation: gem-shimmer 4.2s var(--ease-in-out) infinite;
  }
</style>
