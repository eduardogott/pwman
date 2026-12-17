<script lang="ts">
  let { size = 64 }: { size?: number } = $props();
  const id = `logo-${Math.random().toString(36).slice(2)}`;
</script>

<svg width={size} height={size} viewBox="0 0 256 256" aria-hidden="true">
  <defs>
    <linearGradient {id} x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#7c6cff" />
      <stop offset="1" stop-color="#3f35c9" />
    </linearGradient>
  </defs>
  <rect x="8" y="8" width="240" height="240" rx="56" fill="url(#{id})" />
  <path d="M128 42C150 56 176 64 198 66C198 140 178 192 128 216C78 192 58 140 58 66C80 64 106 56 128 42Z" fill="#fff" />
  <circle cx="128" cy="114" r="20" fill="#4b40d6" />
  <path d="M119 122H137L143 168H113Z" fill="#4b40d6" />
</svg>
