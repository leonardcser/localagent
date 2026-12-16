import { cn } from "./cn.ts";

/** The track of a segmented control or toggle group. */
export const segmentTrack =
  "inline-flex items-stretch gap-0.5 rounded-md bg-fill p-0.5";

/** One segment; selected ones are raised out of the track. */
export function segmentItem(active: boolean, small = false) {
  return cn(
    "inline-flex flex-1 items-center justify-center gap-1.5 whitespace-nowrap rounded-sm px-2.5 font-medium transition-colors duration-100 active:bg-raised",
    small ? "text-sm" : "text-base",
    active
      ? "bg-raised text-fg shadow-[0_0_0_1px_var(--color-border),0_1px_2px_oklch(0_0_0/0.15)]"
      : "text-fg-muted hover:text-fg",
  );
}
