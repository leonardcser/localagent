interface Touching {
  x: number;
  y: number;
  t: number;
  axis: "x" | "y" | null;
}

/** The phone's swipe between days: the day follows the finger, then turns. */
export class DaySwipe {
  /** How far the day is dragged aside, in px. */
  offset = $state(0);
  /** It follows the finger, so it moves without a transition. */
  tracking = $state(false);
  #onturn: (step: number) => void;
  #busy: () => boolean;

  /** `busy` holds swipes back, as while an item is being dragged. */
  constructor(onturn: (step: number) => void, busy: () => boolean) {
    this.#onturn = onturn;
    this.#busy = busy;
  }

  attach = (el: HTMLElement) => {
    let swipe: Touching | null = null;
    const start = (e: TouchEvent) => {
      const onItem = (e.target as HTMLElement).closest("[data-item]");
      const { clientX: x, clientY: y } = e.touches[0];
      swipe =
        e.touches.length === 1 && !onItem
          ? { x, y, t: performance.now(), axis: null }
          : null;
    };
    const move = (e: TouchEvent) => {
      if (!swipe || this.#busy()) return;
      const dx = e.touches[0].clientX - swipe.x;
      const dy = e.touches[0].clientY - swipe.y;
      if (!swipe.axis) {
        if (Math.abs(dx) < 10 && Math.abs(dy) < 10) return;
        swipe.axis = Math.abs(dx) > Math.abs(dy) * 1.2 ? "x" : "y";
      }
      if (swipe.axis !== "x") return;
      e.preventDefault();
      this.tracking = true;
      this.offset = dx;
    };
    const end = (e: TouchEvent) => {
      const s = swipe;
      swipe = null;
      if (s?.axis !== "x") return;
      const dx = (e.changedTouches[0]?.clientX ?? s.x) - s.x;
      const width = el.clientWidth;
      const fast = Math.abs(dx) / (performance.now() - s.t) > 0.4;
      this.tracking = false;
      if (Math.abs(dx) < width * 0.2 && !(fast && Math.abs(dx) > 30))
        this.offset = 0;
      else this.#turn(dx < 0 ? 1 : -1, width);
    };
    el.addEventListener("touchstart", start, { passive: true });
    el.addEventListener("touchmove", move, { passive: false });
    el.addEventListener("touchend", end);
    el.addEventListener("touchcancel", end);
    return () => {
      el.removeEventListener("touchstart", start);
      el.removeEventListener("touchmove", move);
      el.removeEventListener("touchend", end);
      el.removeEventListener("touchcancel", end);
    };
  };

  /** Slides the day out, and the next one in from the other side. */
  #turn(step: number, width: number) {
    this.offset = -step * width;
    setTimeout(() => {
      this.tracking = true;
      this.#onturn(step);
      this.offset = step * width * 0.35;
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          this.tracking = false;
          this.offset = 0;
        }),
      );
    }, 160);
  }
}
