const COPIED = [
  "boxSizing",
  "width",
  "paddingTop",
  "paddingRight",
  "paddingBottom",
  "paddingLeft",
  "borderTopWidth",
  "borderRightWidth",
  "borderBottomWidth",
  "borderLeftWidth",
  "fontFamily",
  "fontSize",
  "fontWeight",
  "fontStyle",
  "letterSpacing",
  "lineHeight",
  "textTransform",
  "wordSpacing",
  "textIndent",
  "tabSize",
] as const;

/**
 * Where the character at `index` of a textarea is on screen, as a zero-width
 * box one line high: the text up to it is laid out in a hidden copy.
 */
export function caretRect(el: HTMLTextAreaElement, index: number): DOMRect {
  const style = getComputedStyle(el);
  const mirror = document.createElement("div");
  for (const key of COPIED) mirror.style[key] = style[key];
  Object.assign(mirror.style, {
    position: "absolute",
    visibility: "hidden",
    top: "0",
    left: "0",
    whiteSpace: "pre-wrap",
    overflowWrap: "break-word",
  });
  mirror.textContent = el.value.slice(0, index);
  const marker = document.createElement("span");
  marker.textContent = "\u200b";
  mirror.append(marker);
  document.body.append(mirror);
  const box = el.getBoundingClientRect();
  const rect = new DOMRect(
    box.left + el.clientLeft + marker.offsetLeft - el.scrollLeft,
    box.top + el.clientTop + marker.offsetTop - el.scrollTop,
    0,
    marker.offsetHeight,
  );
  mirror.remove();
  return rect;
}
