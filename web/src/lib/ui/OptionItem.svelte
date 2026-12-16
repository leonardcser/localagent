<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import type { HTMLButtonAttributes } from "svelte/elements";
import { cn } from "./cn.ts";
import type { IconComponent } from "./types.ts";

// A menu-styled choice for popover pickers (dates, tags, repeat), where a
// bits-ui menu does not fit because the panel also holds inputs.
let {
  label,
  icon: Icon,
  hint,
  checked,
  danger = false,
  class: className,
  ...rest
}: HTMLButtonAttributes & {
  label: string;
  icon?: IconComponent;
  /** Muted text on the right ("Sat 12"). */
  hint?: string;
  /** Shows a check column when defined; checked rows show the mark. */
  checked?: boolean;
  danger?: boolean;
} = $props();
</script>

<button
  type="button"
  role={checked === undefined ? undefined : "menuitemcheckbox"}
  aria-checked={checked}
  class={cn(
    "flex h-ctl-sm w-full select-none items-center gap-2 rounded-sm px-2 text-left text-base outline-none hover:bg-selected focus-visible:bg-selected touch:h-ctl-md",
    danger ? "text-danger hover:bg-danger/12 focus-visible:bg-danger/12" : "text-fg",
    className,
  )}
  {...rest}
>
  {#if checked !== undefined}
    <Check class={cn("size-icon shrink-0 text-accent", !checked && "invisible")} strokeWidth={2} />
  {/if}
  {#if Icon}<Icon class={cn("size-icon shrink-0", !danger && "text-fg-muted")} strokeWidth={1.75} />{/if}
  <span class="min-w-0 flex-1 truncate">{label}</span>
  {#if hint}<span class="shrink-0 text-sm text-fg-subtle tabular-nums">{hint}</span>{/if}
</button>
