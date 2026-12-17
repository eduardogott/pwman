<script lang="ts">
  let { score, size = 64, stroke = 6 }: { score: number; size?: number; stroke?: number } = $props();

  const r = $derived((size - stroke) / 2);
  const c = $derived(2 * Math.PI * r);
  const color = $derived(
    score >= 80 ? "var(--strength-strong)" : score >= 60 ? "var(--strength-good)" : score >= 40 ? "var(--strength-fair)" : score >= 20 ? "var(--strength-weak)" : "var(--strength-very-weak)",
  );
</script>

<div class="ring" style="width: {size}px; height: {size}px">
  <svg width={size} height={size} viewBox="0 0 {size} {size}">
    <circle cx={size / 2} cy={size / 2} {r} fill="none" stroke="var(--surface-alt)" stroke-width={stroke} />
    <circle
      cx={size / 2}
      cy={size / 2}
      {r}
      fill="none"
      stroke={color}
      stroke-width={stroke}
      stroke-linecap="round"
      stroke-dasharray={c}
      stroke-dashoffset={c * (1 - Math.max(0, Math.min(100, score)) / 100)}
      transform="rotate(-90 {size / 2} {size / 2})"
    />
  </svg>
  <span style="font-size: {Math.round(size * 0.32)}px">{score}</span>
</div>

<style>
  .ring {
    position: relative;
    flex: none;
  }

  span {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
  }

  circle {
    transition: stroke-dashoffset 0.4s ease;
  }
</style>
