import type { Attachment } from "svelte/attachments";

const THRESHOLD = 72;
const MAX = 112;

/**
 * Horizontal swipe on a row (touch only): right past the threshold calls
 * `right` (complete), left calls `left` (schedule). The row follows the
 * finger and tints with `--swipe` so CSS can show the pending action.
 */
export function swipe(opts: {
  right: () => void;
  left?: () => void;
}): Attachment<HTMLElement> {
  return (el) => {
    let x0 = 0;
    let y0 = 0;
    let dx = 0;
    let axis: "x" | "y" | null = null;

    function reset() {
      el.style.transition = "transform 180ms var(--ease-out)";
      el.style.transform = "";
      el.dataset.swipe = "";
      dx = 0;
      axis = null;
    }

    function start(e: TouchEvent) {
      x0 = e.touches[0].clientX;
      y0 = e.touches[0].clientY;
      dx = 0;
      axis = null;
      el.style.transition = "";
    }

    function move(e: TouchEvent) {
      const mx = e.touches[0].clientX - x0;
      const my = e.touches[0].clientY - y0;
      if (!axis) {
        if (Math.abs(mx) < 8 && Math.abs(my) < 8) return;
        axis = Math.abs(mx) > Math.abs(my) ? "x" : "y";
      }
      // A long press lifted the row for reordering (see sortable).
      if (axis !== "x" || el.closest("[data-sorting]")) return;
      e.preventDefault();
      const min = opts.left ? -MAX : 0;
      dx = Math.max(min, Math.min(MAX, mx));
      el.style.transform = `translateX(${dx}px)`;
      el.dataset.swipe =
        dx >= THRESHOLD ? "right" : dx <= -THRESHOLD ? "left" : "";
    }

    function end() {
      const d = dx;
      reset();
      if (d >= THRESHOLD) opts.right();
      else if (d <= -THRESHOLD) opts.left?.();
    }

    el.addEventListener("touchstart", start, { passive: true });
    el.addEventListener("touchmove", move, { passive: false });
    el.addEventListener("touchend", end);
    el.addEventListener("touchcancel", reset);
    return () => {
      el.removeEventListener("touchstart", start);
      el.removeEventListener("touchmove", move);
      el.removeEventListener("touchend", end);
      el.removeEventListener("touchcancel", reset);
    };
  };
}
