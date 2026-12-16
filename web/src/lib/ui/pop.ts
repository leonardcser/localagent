import { backOut } from "svelte/easing";

/**
 * Grows in with a slight overshoot: something just changed. As a local `in:`
 * transition it plays on that change only, never when the page first renders.
 */
export function pop(_node: Element, { duration = 320, from = 0.5 } = {}) {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches)
    return { duration: 0 };
  return {
    duration,
    easing: backOut,
    css: (t: number) => `transform: scale(${from + (1 - from) * t})`,
  };
}
