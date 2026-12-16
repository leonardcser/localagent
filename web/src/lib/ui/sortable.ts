import type { Attachment } from "svelte/attachments";

/** Touch: how long a press waits before it lifts the row. */
const LIFT_MS = 300;
/** Touch: a press held still this long opens the context menu instead. */
const MENU_MS = 700;
/** Movement that turns a press into a drag (mouse) or a scroll (touch). */
const SLOP = 6;
/** Distance from a scroll edge that scrolls, and the speed at the edge. */
const EDGE = 56;
const SPEED = 16;
/** Controls inside a row that keep their own pointer behavior. */
const CONTROLS =
  "input,textarea,select,[contenteditable],[role=checkbox]:not(.row-main),a:not(.row-main),button:not(.row-main)";

export interface SortableOptions {
  /**
   * Where `id` may go in `list` when the pointer is at `index` of its items
   * (without the dragged one): the index it lands at, or null when the list
   * does not take it.
   */
  place: (id: string, list: string, index: number) => number | null;
  /** Moves `id` to `index` of `list`. Only called for a real change. */
  drop: (id: string, list: string, index: number) => void;
}

interface List {
  key: string;
  el: HTMLElement;
  /** Items without the dragged one. */
  items: HTMLElement[];
  /** Item centers in the list's content coordinates, at lift. */
  mids: number[];
  gap: number;
  /** Items outside [lo, hi) cannot be passed; null: the list refuses the item. */
  range: [number, number] | null;
}

interface Drag {
  id: string;
  el: HTMLElement;
  ghost: HTMLElement;
  /** Pointer offset inside the row, so the ghost does not jump. */
  dx: number;
  dy: number;
  height: number;
  lists: List[];
  source: List;
  from: number;
  target: { list: List; index: number } | null;
  x: number;
  y: number;
  /** Whether the pointer left the lift point, which makes it a drag. */
  moved: boolean;
  frame: number;
}

/**
 * Drag to reorder: on a container holding lists (`data-sort-list` names one)
 * of items (`data-sort-id`). Mouse drags start after a small move, touch
 * after a long press, so clicks, scrolling and swipes keep working. An item
 * with a `[data-sort-handle]` only drags from it. The lifted item follows the
 * pointer, the others make room, and rows it may not pass are dimmed.
 */
export function sortable(opts: SortableOptions): Attachment<HTMLElement> {
  return (root) => {
    let drag: Drag | null = null;
    let press: {
      el: HTMLElement;
      x: number;
      y: number;
      timer?: ReturnType<typeof setTimeout>;
    } | null = null;

    const listsIn = () =>
      [...root.querySelectorAll<HTMLElement>("[data-sort-list]")].map((el) => ({
        el,
        items: [...el.querySelectorAll<HTMLElement>("[data-sort-id]")].filter(
          (i) => i.closest("[data-sort-list]") === el,
        ),
      }));

    function startable(target: EventTarget | null): HTMLElement | null {
      if (!(target instanceof Element)) return null;
      const item = target.closest<HTMLElement>("[data-sort-id]");
      if (!item || !root.contains(item)) return null;
      const handle = item.querySelector("[data-sort-handle]");
      if (handle && !handle.contains(target)) return null;
      return target.closest(CONTROLS) ? null : item;
    }

    function lift(el: HTMLElement, x: number, y: number) {
      const id = el.dataset.sortId ?? "";
      const rect = el.getBoundingClientRect();
      const lists: List[] = [];
      let source: List | null = null;
      let from = 0;
      for (const { el: listEl, items } of listsIn()) {
        const key = listEl.dataset.sortList ?? "";
        const rects = items.map((i) => i.getBoundingClientRect());
        const gap =
          rects.length > 1 ? Math.max(0, rects[1].top - rects[0].bottom) : 0;
        const index = items.indexOf(el);
        const others = items.filter((i) => i !== el);
        const base = listEl.getBoundingClientRect().top - listEl.scrollTop;
        const list: List = {
          key,
          el: listEl,
          items: others,
          mids: rects
            .filter((_, i) => i !== index)
            .map((r) => (r.top + r.bottom) / 2 - base),
          gap,
          range: null,
        };
        const lo = opts.place(id, key, 0);
        const hi = opts.place(id, key, others.length);
        list.range = lo === null || hi === null ? null : [lo, hi];
        if (index >= 0) {
          source = list;
          from = index;
        }
        lists.push(list);
      }
      if (!source) return;

      const ghost = el.cloneNode(true) as HTMLElement;
      ghost.removeAttribute("data-sort-id");
      ghost.setAttribute("aria-hidden", "true");
      Object.assign(ghost.style, {
        position: "fixed",
        left: `${rect.left}px`,
        top: `${rect.top}px`,
        width: `${rect.width}px`,
        height: `${rect.height}px`,
        margin: "0",
        zIndex: "60",
        pointerEvents: "none",
        borderRadius: "8px",
        background: "var(--color-raised)",
        boxShadow: "var(--shadow-float)",
        transition: "scale 150ms var(--ease-out)",
        scale: "1",
      });
      document.body.append(ghost);
      requestAnimationFrame(() => (ghost.style.scale = "1.02"));

      el.style.opacity = "0";
      for (const list of lists)
        list.items.forEach((item, j) => {
          item.style.transition =
            "transform 160ms var(--ease-out), opacity 160ms";
          // Dimmed: rows the item cannot pass in its own list, and every row
          // of a list that refuses it. Another list that takes it stays lit.
          const reachable =
            list.range &&
            (list !== source || (j >= list.range[0] && j < list.range[1]));
          if (!reachable) item.style.opacity = "0.4";
        });
      root.dataset.sorting = "";
      document.documentElement.style.userSelect = "none";
      document.documentElement.style.cursor = "grabbing";

      drag = {
        id,
        el,
        ghost,
        dx: x - rect.left,
        dy: y - rect.top,
        height: rect.height,
        lists,
        source,
        from,
        target: { list: source, index: from },
        x,
        y,
        moved: false,
        frame: requestAnimationFrame(autoscroll),
      };
    }

    /** The list under the pointer, or the nearest one. */
    function listAt(x: number, y: number): List | null {
      if (!drag) return null;
      let best: List | null = null;
      let distance = Infinity;
      for (const list of drag.lists) {
        const r = list.el.getBoundingClientRect();
        const ddx = x < r.left ? r.left - x : x > r.right ? x - r.right : 0;
        const ddy = y < r.top ? r.top - y : y > r.bottom ? y - r.bottom : 0;
        const d = ddx * 4 + ddy;
        if (d < distance) {
          distance = d;
          best = list;
        }
      }
      return best;
    }

    function move(x: number, y: number) {
      if (!drag) return;
      const r = drag.el.getBoundingClientRect();
      drag.moved ||=
        Math.hypot(x - drag.dx - r.left, y - drag.dy - r.top) > SLOP;
      drag.x = x;
      drag.y = y;
      drag.ghost.style.transform = `translate(${x - drag.dx - parseFloat(drag.ghost.style.left)}px, ${y - drag.dy - parseFloat(drag.ghost.style.top)}px)`;

      const list = listAt(x, y);
      let target: Drag["target"] = null;
      if (list) {
        const base = list.el.getBoundingClientRect().top - list.el.scrollTop;
        const at = y - base;
        const index = list.mids.filter((m) => m < at).length;
        const placed = opts.place(drag.id, list.key, index);
        if (placed !== null) target = { list, index: placed };
      }
      drag.target = target;
      layout();
    }

    /** Shifts the rows so the dragged one has a gap at its target. */
    function layout() {
      if (!drag) return;
      const { source, from, height } = drag;
      const target = drag.target ?? { list: source, index: from };
      for (const list of drag.lists) {
        // The list the item would move to, other than its own, is marked.
        list.el.toggleAttribute(
          "data-sort-over",
          list === target.list && list !== source,
        );
        const room = height + (list.gap || source.gap);
        list.items.forEach((item, j) => {
          let shift = 0;
          if (list === source) {
            const was = j < from ? j : j + 1;
            const now =
              target.list === source ? (j < target.index ? j : j + 1) : j;
            shift = (now - was) * room;
          } else if (list === target.list && j >= target.index) {
            shift = room;
          }
          item.style.transform = shift ? `translateY(${shift}px)` : "";
        });
      }
    }

    function scroller(el: HTMLElement | null, axis: "x" | "y"): HTMLElement {
      for (let n = el; n && n !== document.body; n = n.parentElement) {
        const style = getComputedStyle(n);
        const overflow = axis === "y" ? style.overflowY : style.overflowX;
        const room =
          axis === "y"
            ? n.scrollHeight > n.clientHeight
            : n.scrollWidth > n.clientWidth;
        if (room && /(auto|scroll)/.test(overflow)) return n;
      }
      return document.scrollingElement as HTMLElement;
    }

    /** Scrolls the list's scroller (and the board sideways) near its edges. */
    function autoscroll() {
      if (!drag) return;
      const { x, y } = drag;
      const listEl = (drag.target?.list ?? listAt(x, y))?.el ?? root;
      let moved = false;
      for (const axis of ["y", "x"] as const) {
        const s = scroller(listEl, axis);
        const r = s.getBoundingClientRect();
        const [p, lo, hi] =
          axis === "y" ? [y, r.top, r.bottom] : [x, r.left, r.right];
        const step =
          p < lo + EDGE
            ? -SPEED * (1 - Math.max(0, p - lo) / EDGE)
            : p > hi - EDGE
              ? SPEED * (1 - Math.max(0, hi - p) / EDGE)
              : 0;
        if (!step) continue;
        const before = axis === "y" ? s.scrollTop : s.scrollLeft;
        if (axis === "y") s.scrollTop += step;
        else s.scrollLeft += step;
        moved ||= (axis === "y" ? s.scrollTop : s.scrollLeft) !== before;
      }
      if (moved) move(x, y);
      drag.frame = requestAnimationFrame(autoscroll);
    }

    function finish(commit: boolean) {
      if (!drag) return;
      const d = drag;
      drag = null;
      cancelAnimationFrame(d.frame);
      const t = d.target;
      const changed =
        commit && t && !(t.list === d.source && t.index === d.from);
      if (changed) opts.drop(d.id, t.list.key, t.index);

      // After the views re-render: drop the shifts, fly the ghost home.
      requestAnimationFrame(() => {
        for (const list of d.lists) list.el.removeAttribute("data-sort-over");
        for (const list of d.lists)
          for (const item of list.items)
            Object.assign(item.style, {
              transition: "",
              transform: "",
              opacity: "",
            });
        const home =
          root.querySelector<HTMLElement>(
            `[data-sort-id="${CSS.escape(d.id)}"]`,
          ) ?? d.el;
        home.style.opacity = "0";
        if (home !== d.el) d.el.style.opacity = "";
        const r = home.getBoundingClientRect();
        const left = parseFloat(d.ghost.style.left);
        const top = parseFloat(d.ghost.style.top);
        Object.assign(d.ghost.style, {
          transition:
            "transform 160ms var(--ease-out), scale 160ms var(--ease-out), box-shadow 160ms",
          transform: `translate(${r.left - left}px, ${r.top - top}px)`,
          scale: "1",
          boxShadow: "none",
        });
        const done = () => {
          home.style.opacity = "";
          d.ghost.remove();
        };
        d.ghost.addEventListener("transitionend", done, { once: true });
        setTimeout(done, 240);
      });
      delete root.dataset.sorting;
      document.documentElement.style.userSelect = "";
      document.documentElement.style.cursor = "";
    }

    // Mouse: press, then move past the slop.
    function pointerdown(e: PointerEvent) {
      if (e.pointerType !== "mouse" || e.button !== 0 || drag) return;
      const el = startable(e.target);
      if (!el) return;
      press = { el, x: e.clientX, y: e.clientY };
      addEventListener("pointermove", pointermove);
      addEventListener("pointerup", pointerup, { once: true });
    }
    function pointermove(e: PointerEvent) {
      if (!drag && press) {
        if (Math.hypot(e.clientX - press.x, e.clientY - press.y) < SLOP) return;
        lift(press.el, press.x, press.y);
        press = null;
      }
      move(e.clientX, e.clientY);
    }
    function pointerup() {
      removeEventListener("pointermove", pointermove);
      press = null;
      if (!drag) return;
      finish(true);
      // The release would click the row and open it.
      const swallow = (e: Event) => {
        e.stopPropagation();
        e.preventDefault();
      };
      addEventListener("click", swallow, { capture: true, once: true });
      setTimeout(() =>
        removeEventListener("click", swallow, { capture: true }),
      );
    }

    // Touch: a long press lifts; moving first scrolls or swipes instead.
    function touchstart(e: TouchEvent) {
      if (drag || e.touches.length !== 1) return;
      const el = startable(e.target);
      if (!el) return;
      const { clientX: x, clientY: y } = e.touches[0];
      press = {
        el,
        x,
        y,
        timer: setTimeout(() => {
          if (!press) return;
          lift(press.el, press.x, press.y);
          press = null;
          navigator.vibrate?.(8);
          setTimeout(() => {
            if (drag && !drag.moved) finish(false);
          }, MENU_MS - LIFT_MS);
        }, LIFT_MS),
      };
    }
    function touchmove(e: TouchEvent) {
      const { clientX: x, clientY: y } = e.touches[0];
      if (press && Math.hypot(x - press.x, y - press.y) > SLOP) {
        clearTimeout(press.timer);
        press = null;
      }
      if (!drag) return;
      e.preventDefault();
      move(x, y);
    }
    function touchend(e: TouchEvent) {
      if (press) clearTimeout(press.timer);
      press = null;
      if (!drag) return;
      e.preventDefault();
      finish(e.type === "touchend");
    }
    function keydown(e: KeyboardEvent) {
      if (drag && e.key === "Escape") {
        e.preventDefault();
        finish(false);
      }
    }
    // A long press held still opens the context menu instead.
    function contextmenu() {
      if (drag && !drag.moved) finish(false);
    }

    root.style.setProperty("-webkit-touch-callout", "none");
    root.addEventListener("pointerdown", pointerdown);
    root.addEventListener("touchstart", touchstart, { passive: true });
    root.addEventListener("touchmove", touchmove, { passive: false });
    root.addEventListener("touchend", touchend);
    root.addEventListener("touchcancel", touchend);
    root.addEventListener("contextmenu", contextmenu);
    addEventListener("keydown", keydown);
    return () => {
      finish(false);
      root.removeEventListener("pointerdown", pointerdown);
      root.removeEventListener("touchstart", touchstart);
      root.removeEventListener("touchmove", touchmove);
      root.removeEventListener("touchend", touchend);
      root.removeEventListener("touchcancel", touchend);
      root.removeEventListener("contextmenu", contextmenu);
      removeEventListener("pointermove", pointermove);
      removeEventListener("keydown", keydown);
    };
  };
}
