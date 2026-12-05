<script lang="ts">
import { Dialog } from "bits-ui";
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";

let {
  open = $bindable(false),
  title,
  hideTitle = false,
  class: className,
  children,
}: {
  open?: boolean;
  /** Required for screen readers; visually hidden with `hideTitle`. */
  title: string;
  hideTitle?: boolean;
  class?: string;
  children: Snippet;
} = $props();
</script>

<!-- A centered dialog on desktop, a bottom sheet on narrow screens. -->
<Dialog.Root bind:open>
  <Dialog.Portal>
    <Dialog.Overlay
      class="fixed inset-0 z-50 bg-scrim data-[state=open]:animate-[fade-in_160ms_var(--ease-out)]"
    />
    <Dialog.Content
      class={cn(
        "fixed z-50 flex max-h-[85dvh] flex-col overflow-hidden bg-raised shadow-float outline-none",
        "inset-x-0 bottom-0 rounded-t-xl pb-safe data-[state=open]:animate-[sheet-in_220ms_var(--ease-out)]",
        "md:inset-x-auto md:bottom-auto md:left-1/2 md:top-[14vh] md:w-full md:max-w-lg md:-translate-x-1/2 md:rounded-xl md:pb-0 md:data-[state=open]:animate-[pop-in_160ms_var(--ease-out)]",
        className,
      )}
    >
      <Dialog.Title class={hideTitle ? "sr-only" : "px-4 pt-4 text-lg font-semibold"}>
        {title}
      </Dialog.Title>
      {@render children()}
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
