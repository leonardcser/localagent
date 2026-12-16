import type { Snippet } from "svelte";

/** A page's own content for the detail drawer (the calendar's block editor). */
export interface PageDetail {
  /** Names the drawer for screen readers. */
  title: string;
  /** Gets whether it renders in a sheet. */
  body: Snippet<[sheet: boolean]>;
  close: () => void;
}

/**
 * The detail drawer shows the open task, or else the current page's own
 * detail. It docks beside reading-column pages; pages that fill the pane
 * float it over themselves, so opening it never squeezes them.
 */
class Detail {
  overlay = $state(false);
  page = $state.raw<PageDetail | null>(null);
}

export const detail = new Detail();

/** Floats the drawer over the calling page while it is mounted. */
export function floatDetail() {
  $effect(() => {
    detail.overlay = true;
    return () => {
      detail.overlay = false;
    };
  });
}

/** Shows the calling page's detail in the drawer whenever `get` returns one. */
export function showPageDetail(get: () => PageDetail | null) {
  $effect(() => {
    detail.page = get();
    return () => {
      detail.page = null;
    };
  });
}
