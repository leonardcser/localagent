/** Below this, a shorter visual viewport is browser chrome, not a keyboard. */
const MIN_KEYBOARD = 120;

/**
 * The on-screen keyboard. Phones keep the page's size when it opens and pan
 * the whole page to reveal a field near the bottom (the agent composer). iOS
 * then stops tracking the caret and repainting text in that field. The shell
 * instead ends where the keyboard starts, so nothing pans.
 */
class Keyboard {
  /** Height of the page left above the keyboard in px, or null when closed. */
  visible = $state<number | null>(null);
}

export const keyboard = new Keyboard();

/** Follows the keyboard through the visual viewport. Returns a cleanup. */
export function trackKeyboard(): () => void {
  const vv = window.visualViewport;
  if (!vv) return () => {};
  const view = vv;
  function update() {
    // A pinch zoom shrinks the visual viewport too; scale it back out.
    const height = Math.round(view.height * view.scale);
    keyboard.visible =
      window.innerHeight - height >= MIN_KEYBOARD ? height : null;
    if (keyboard.visible !== null && (window.scrollY || view.offsetTop))
      window.scrollTo(0, 0);
  }
  update();
  view.addEventListener("resize", update);
  view.addEventListener("scroll", update);
  return () => {
    view.removeEventListener("resize", update);
    view.removeEventListener("scroll", update);
  };
}
