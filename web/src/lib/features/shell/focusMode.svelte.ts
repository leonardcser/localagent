/** Focus mode: the sidebar and the tab bar step aside for a page that offers it. */
class FocusMode {
  /** Whether the current page offers focus mode. */
  offered = $state(false);
  on = $state(false);

  toggle() {
    this.on = this.offered && !this.on;
  }
}

export const focusMode = new FocusMode();

/** Lets a page offer focus mode, toggled with "f". Returns a cleanup function. */
export function offerFocusMode(): () => void {
  focusMode.offered = true;
  return () => {
    focusMode.offered = false;
    focusMode.on = false;
  };
}
