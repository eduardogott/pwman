<script lang="ts">
  import { contextMenu } from "../lib/menu.svelte";
  import MenuList from "./MenuList.svelte";
</script>

<svelte:window
  onmousedown={(e) => {
    if (contextMenu.current && !(e.target as HTMLElement).closest?.(".menu")) contextMenu.close();
  }}
  onblur={() => contextMenu.close()}
  onresize={() => contextMenu.close()}
/>

{#if contextMenu.current}
  {#key contextMenu.current}
    <MenuList
      items={contextMenu.current.items}
      x={contextMenu.current.x}
      y={contextMenu.current.y}
      onclose={() => contextMenu.close()}
    />
  {/key}
{/if}
