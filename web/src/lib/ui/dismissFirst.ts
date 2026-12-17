const FLOATING =
  "[role=menu][data-state=open], [data-popover-content][data-state=open]";

/**
 * For a surface that acts where it is pressed: a press that closes an open
 * menu or popover does only that. Its pointerdown arrives with its default
 * prevented, since stopping it would keep the menu open, and its click not at
 * all.
 */
export function dismissFirst(node: HTMLElement) {
  let dismissing = false;
  const pointerdown = (e: PointerEvent) => {
    dismissing = e.button === 0 && !!document.querySelector(FLOATING);
    if (dismissing) e.preventDefault();
  };
  const click = (e: MouseEvent) => {
    if (dismissing) e.stopPropagation();
    dismissing = false;
  };
  node.addEventListener("pointerdown", pointerdown, true);
  node.addEventListener("click", click, true);
  return () => {
    node.removeEventListener("pointerdown", pointerdown, true);
    node.removeEventListener("click", click, true);
  };
}
