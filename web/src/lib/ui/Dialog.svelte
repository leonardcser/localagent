<script lang="ts">
import X from "@lucide/svelte/icons/x";
import { Dialog } from "bits-ui";
import type { Snippet } from "svelte";
import { cn } from "./cn.ts";
import IconButton from "./IconButton.svelte";
import Pane from "./Pane.svelte";

type Size = "sm" | "md" | "lg";

let {
  open = $bindable(false),
  title,
  subtitle,
  leading,
  trailing,
  size = "md",
  dismissible = true,
  bare = false,
  fill = false,
  class: className,
  children,
  footer,
}: {
  open?: boolean;
  title: string;
  /** A muted line under the title. */
  subtitle?: string;
  /** Before the title, such as an icon badge. */
  leading?: Snippet;
  /** Between the title and the close button. */
  trailing?: Snippet;
  /** Width on wide screens: a question, a form, a reference. */
  size?: Size;
  /** Shows the close button. Questions leave it out: their buttons answer. */
  dismissible?: boolean;
  /** The children bring their own Pane; the title only names the dialog. */
  bare?: boolean;
  /** As a sheet, take the full height whatever the content. */
  fill?: boolean;
  /** Extra classes for the scrolling body. */
  class?: string;
  children: Snippet;
  /** The action bar: the form's primary button, a destructive one first. */
  footer?: Snippet;
} = $props();

const widths: Record<Size, string> = {
  sm: "md:max-w-sm",
  md: "md:max-w-lg",
  lg: "md:max-w-2xl",
};

let content = $state<HTMLElement | null>(null);

// As a sheet, drag the handle or the header down to dismiss it.
let dragY = $state(0);
let startY = $state<number | null>(null);

function grab(e: TouchEvent) {
  const target = e.target as Element;
  if (matchMedia("(min-width: 56.25rem)").matches) return;
  if (!target.closest("header, [data-grab]")) return;
  if (target.closest("button, a, input, textarea, select, [role=radiogroup]"))
    return;
  startY = e.touches[0].clientY;
}

function drag(e: TouchEvent) {
  if (startY !== null) dragY = Math.max(0, e.touches[0].clientY - startY);
}

function release() {
  if (startY === null) return;
  if (dragY > 96) open = false;
  startY = null;
  dragY = 0;
}
</script>

<!-- A dialog centered on wide screens, a bottom sheet on narrow ones. Both
     share the Pane layout: a header with the title and a close button, the
     body, and the footer's actions. -->
<Dialog.Root bind:open>
  <Dialog.Portal>
    <Dialog.Overlay
      class="fixed inset-0 z-50 bg-scrim data-[state=open]:animate-[fade-in_160ms_var(--ease-out)]"
    />
    <Dialog.Content
      bind:ref={content}
      onOpenAutoFocus={(e) => {
        // Focus the field asked for, else the dialog itself: no tooltip pops
        // on the close button and no keyboard slides up on the iPhone.
        e.preventDefault();
        (content?.querySelector<HTMLElement>("[autofocus]") ?? content)?.focus();
      }}
      ontouchstart={grab}
      ontouchmove={drag}
      ontouchend={release}
      ontouchcancel={release}
      style={dragY ? `transform: translateY(${dragY}px)` : undefined}
      class={cn(
        "fixed z-50 flex max-h-[85dvh] flex-col overflow-hidden bg-raised shadow-float outline-none",
        "inset-x-0 bottom-0 rounded-t-xl data-[state=open]:animate-[sheet-in_220ms_var(--ease-out)]",
        "md:inset-x-auto md:bottom-auto md:left-1/2 md:top-[12vh] md:max-h-[76vh] md:w-[calc(100vw-2rem)] md:-translate-x-1/2 md:rounded-xl md:data-[state=open]:animate-[pop-in_160ms_var(--ease-out)]",
        widths[size],
        fill && "max-md:h-[calc(100dvh-env(safe-area-inset-top,0px)-0.75rem)] max-md:max-h-none",
        startY === null && "max-md:transition-transform max-md:duration-200 max-md:ease-(--ease-out)",
      )}
    >
      <div data-grab class="flex h-5 shrink-0 items-center justify-center md:hidden" aria-hidden="true">
        <span class="h-1 w-9 rounded-full bg-fill-strong"></span>
      </div>
      {#if bare}
        <Dialog.Title class="sr-only">{title}</Dialog.Title>
        {@render children()}
      {:else}
        <Pane {footer} class={className}>
          {#snippet header()}
            {@render leading?.()}
            <div class="min-w-0 flex-1">
              <Dialog.Title class="truncate text-base font-semibold">{title}</Dialog.Title>
              {#if subtitle}
                <Dialog.Description class="truncate text-sm text-fg-muted">{subtitle}</Dialog.Description>
              {/if}
            </div>
            {@render trailing?.()}
            {#if dismissible}
              <IconButton icon={X} label="Close" shortcut="esc" class="-mr-1.5" onclick={() => (open = false)} />
            {/if}
          {/snippet}
          {@render children()}
        </Pane>
      {/if}
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
