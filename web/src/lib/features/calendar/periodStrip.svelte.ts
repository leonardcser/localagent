import { tick, untrack } from "svelte";
import { prefersReducedMotion } from "svelte/motion";
import { addDays, daysBetween } from "#lib/domain/dates.ts";

/** Periods drawn on each side of the one in view, for a swipe to scroll into. */
const SIDE = 2;
/** Space left around an item scrolled into the open, in px. */
const GAP = 8;

interface Options {
  /**
   * The scroll container. Its scroll padding is what covers the days: the
   * hours column on the left, the open drawer on the right.
   */
  scroller: () => HTMLElement | undefined;
  /** First day of the period in view. */
  first: () => string;
  /** Days in a period: 1 or 7, or 0 when there is no strip. */
  length: () => number;
  /** The drawer is open: the scroll may rest between periods. */
  covered: () => boolean;
  /** The user scrolled this many periods on. */
  onmove: (steps: number) => void;
}

/**
 * Days or weeks side by side in one native scroller, endless both ways. A few
 * periods are drawn at a time: once a scroll comes to rest, the strip is
 * redrawn around it, with the scroll position moved along so nothing shifts.
 */
export class PeriodStrip {
  #options: Options;
  #origin = $state("");
  /** The scroll snaps to periods. Off while it glides to one from in between. */
  snap = $state(true);
  /** Width of the scroller, which the days scale with. */
  width = $state(0);
  #gliding = false;
  /** Length of the periods the scroll position was last set for. */
  #placed = 0;

  days = $derived.by(() => {
    const length = this.#options.length();
    const start = addDays(this.#origin, -SIDE * length);
    return Array.from({ length: (2 * SIDE + 1) * length }, (_, i) =>
      addDays(start, i),
    );
  });

  constructor(options: Options) {
    this.#options = options;
    this.#origin = options.first();

    $effect(() => {
      const el = options.scroller();
      if (el) return untrack(() => this.#listen(el));
    });

    // Another period, unless the user scrolled there: go to it.
    $effect(() => {
      const first = options.first();
      const length = options.length();
      if (!options.scroller()) return;
      untrack(() => {
        if (length === this.#placed && this.days.includes(first)) {
          if (length && this.#steps()) this.glide();
          return;
        }
        this.#placed = length;
        this.#origin = first;
        void tick().then(() => this.#place());
      });
    });

    $effect(() => {
      if (options.covered()) this.snap = false;
      else untrack(() => this.glide());
    });
  }

  /** Scrolls smoothly to the period in view. */
  glide() {
    const el = this.#options.scroller();
    if (!el || !this.#options.length()) return;
    const left = this.#left();
    this.#gliding = Math.abs(el.scrollLeft - left) >= 1;
    if (this.#gliding) this.#scroll(el, left);
    else this.snap = !this.#options.covered();
  }

  /** Scrolls sideways, no more than needed, to bring the selection into the open. */
  uncover() {
    const el = this.#options.scroller();
    if (!el) return;
    const start = el.getBoundingClientRect().left;
    const from = start + padding(el).left;
    const to = start + el.clientWidth - padding(el).right;
    const moves = [...el.querySelectorAll("[data-active]")].map((item) => {
      const { left, right } = item.getBoundingClientRect();
      if (left < from) return left - GAP - from;
      // What is wider than the open part shows its start.
      const beyond = Math.min(right + GAP - to, left - GAP - from);
      return right > to ? Math.max(0, beyond) : 0;
    });
    // An item over several days needs only one of them in the open.
    const by = moves.toSorted((a, b) => Math.abs(a) - Math.abs(b))[0];
    if (by) this.#scroll(el, el.scrollLeft + by);
  }

  #listen(el: HTMLElement) {
    const observer = new ResizeObserver(() => {
      if (el.clientWidth === this.width) return;
      this.width = el.clientWidth;
      this.#place();
    });
    observer.observe(el);

    const settle = () => void this.#settle();
    let timer: ReturnType<typeof setTimeout>;
    const onscroll = () => {
      if (!this.#gliding) this.#follow();
      if ("onscrollend" in window) return;
      clearTimeout(timer);
      timer = setTimeout(settle, 150);
    };

    // A notch of a mouse wheel is too short to reach the next period, and
    // would snap back: it turns one instead. Trackpads start off with far
    // smaller steps, and scroll natively.
    let last = 0;
    let notched = false;
    const onwheel = (e: WheelEvent) => {
      const by = e.deltaX || (e.shiftKey ? e.deltaY : 0);
      if (!by || !this.snap || !this.#options.length()) return;
      if (e.timeStamp - last > 200)
        notched = e.deltaMode !== 0 || Math.abs(by) >= 100;
      last = e.timeStamp;
      if (!notched) return;
      e.preventDefault();
      this.#options.onmove(Math.sign(by));
    };

    el.addEventListener("scroll", onscroll, { passive: true });
    el.addEventListener("scrollend", settle);
    el.addEventListener("wheel", onwheel, { passive: false });
    return () => {
      clearTimeout(timer);
      observer.disconnect();
      el.removeEventListener("scroll", onscroll);
      el.removeEventListener("scrollend", settle);
      el.removeEventListener("wheel", onwheel);
    };
  }

  #scroll(el: HTMLElement, left: number) {
    const behavior = prefersReducedMotion.current ? "instant" : "smooth";
    el.scrollTo({ left, behavior });
  }

  /** Where the period in view starts, in px. */
  #left() {
    return this.#index() * this.#period();
  }

  #index() {
    const { first, length } = this.#options;
    return daysBetween(this.days[0], first()) / length();
  }

  /** Width of one period in px. */
  #period() {
    const el = this.#options.scroller();
    return el ? el.clientWidth - padding(el).left : 0;
  }

  /** Periods from the one in view to the one scrolled to. */
  #steps() {
    const { scroller, covered, length } = this.#options;
    // Beside the drawer, it is the one of the first day showing.
    const bias = covered() ? 0.5 / length() : 0.5;
    const left = scroller()?.scrollLeft ?? 0;
    const at = Math.floor(left / this.#period() + bias);
    return Math.max(0, Math.min(2 * SIDE, at)) - this.#index();
  }

  #place() {
    const el = this.#options.scroller();
    if (!el || !this.#options.length()) return;
    this.#gliding = false;
    el.scrollTo({ left: this.#left(), behavior: "instant" });
  }

  #follow() {
    const steps = this.#options.length() && this.#steps();
    if (steps) this.#options.onmove(steps);
  }

  async #settle() {
    const el = this.#options.scroller();
    if (!el || !this.#options.length()) return;
    this.#gliding = false;
    this.#follow();
    this.snap = !this.#options.covered();
    const beyond = this.#index() - SIDE;
    if (!beyond) return;
    const left = el.scrollLeft - beyond * this.#period();
    this.#origin = this.#options.first();
    await tick();
    el.scrollTo({ left, behavior: "instant" });
  }
}

/** Scroll padding in px. */
function padding(el: HTMLElement) {
  const { scrollPaddingLeft, scrollPaddingRight } = getComputedStyle(el);
  return {
    left: Number.parseFloat(scrollPaddingLeft) || 0,
    right: Number.parseFloat(scrollPaddingRight) || 0,
  };
}
