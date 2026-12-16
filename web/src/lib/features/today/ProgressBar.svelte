<script lang="ts">
let {
  total,
  done,
  required,
  partial = [],
  tone = "habit",
  label,
}: {
  total: number;
  done: number;
  /** How many win: a marker shows where, unless it is all of them. */
  required: number;
  /** Shares of the open ones already under way, largest first. */
  partial?: number[];
  tone?: "habit" | "focus";
  label: string;
} = $props();
</script>

<div role="progressbar" aria-label={label} aria-valuenow={Math.floor(done * 100 / total)}
  aria-valuetext="{done} of {total} complete, goal {required}" class="relative flex h-3" style:gap="{Math.min(1, 28 / total)}%">
  {#each Array(total) as _, i}
    {@const complete = i < done}
    <span class="flex-1 overflow-hidden rounded-xs bg-fill-strong">
      <span class="block h-full rounded-[inherit] transition-[width,opacity] duration-300 ease-out {tone === 'focus' ? 'bg-focus' : 'bg-habit-fill'} {complete ? '' : 'opacity-45'}"
        style:width="{complete ? 100 : (partial[i - done] ?? 0) * 100}%"></span>
    </span>
  {/each}
  {#if required < total}
    <span class="absolute -top-1 -bottom-1 w-0.5 -translate-x-1/2 rounded-full bg-fg ring-1 ring-bg" style:left="{100 * required / total}%" title="Goal: {required} of {total}"></span>
  {/if}
</div>
