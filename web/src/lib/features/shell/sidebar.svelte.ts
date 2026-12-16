// The desktop sidebar's width, or its icon rail. Remembered on this device.

const KEY = "sidebar";

export const SIDEBAR_MIN = 200;
export const SIDEBAR_MAX = 360;
const SIDEBAR_DEFAULT = 240;
/** The icon rail's width. */
export const SIDEBAR_RAIL = 52;
/** A drag this far under the minimum folds the sidebar into its rail. */
const COLLAPSE_AT = SIDEBAR_MIN - 60;

function stored(): { width: number; collapsed: boolean } {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    const width = Number(v.width);
    return {
      width:
        width >= SIDEBAR_MIN && width <= SIDEBAR_MAX ? width : SIDEBAR_DEFAULT,
      collapsed: v.collapsed === true,
    };
  } catch {
    return { width: SIDEBAR_DEFAULT, collapsed: false };
  }
}

class SidebarState {
  #state = $state(
    typeof localStorage === "undefined"
      ? { width: SIDEBAR_DEFAULT, collapsed: false }
      : stored(),
  );

  get width() {
    return this.#state.width;
  }

  get collapsed() {
    return this.#state.collapsed;
  }

  /** The width on screen: the rail when collapsed. */
  get shown() {
    return this.collapsed ? SIDEBAR_RAIL : this.width;
  }

  toggle() {
    this.#save({ ...this.#state, collapsed: !this.collapsed });
  }

  /** Follows a drag of the edge to `px`: far enough left folds into the rail. */
  resizeTo(px: number) {
    if (px < COLLAPSE_AT) {
      this.#save({ ...this.#state, collapsed: true });
      return;
    }
    const width = Math.round(Math.max(SIDEBAR_MIN, Math.min(SIDEBAR_MAX, px)));
    this.#save({ width, collapsed: false });
  }

  #save(next: { width: number; collapsed: boolean }) {
    this.#state = next;
    localStorage.setItem(KEY, JSON.stringify(next));
  }
}

export const sidebar = new SidebarState();
