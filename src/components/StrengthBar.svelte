<script lang="ts">
  import { strengthLabel, strengthVar } from "../lib/format";

  let { score, label, compact = false }: { score: number; label: string; compact?: boolean } = $props();
</script>

<div class="strength" class:compact>
  <div class="track"><div class="fill" style="width: {Math.max(3, score)}%; background: {strengthVar(label)}"></div></div>
  <span class="label" style="color: {strengthVar(label)}">{strengthLabel(label)}{#if !compact}&nbsp; {score}/100{/if}</span>
</div>

<style>
  .strength {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .track {
    flex: 1;
    height: 8px;
    border-radius: 4px;
    background: var(--surface-alt);
    overflow: hidden;
  }

  .compact .track {
    height: 5px;
  }

  .fill {
    height: 100%;
    border-radius: 4px;
    transition: width 0.25s ease, background 0.25s;
  }

  .label {
    min-width: 96px;
    font-size: 13px;
    font-weight: 650;
    white-space: nowrap;
    text-align: right;
  }

  .compact .label {
    min-width: 64px;
    font-size: 12px;
  }
</style>
