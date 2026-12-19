import { type ClassValue, clsx } from "clsx";
import { extendTailwindMerge } from "tailwind-merge";

// Teach tailwind-merge the custom size and spacing tokens so `h-ctl-sm`
// overrides `h-ctl-md` instead of being kept side by side.
const merge = extendTailwindMerge({
  extend: {
    theme: {
      spacing: [
        "ctl-sm",
        "ctl-md",
        "ctl-lg",
        "row",
        "gutter",
        "icon",
        "drawer",
        "hours",
      ],
      text: ["xs", "sm", "base", "lg", "xl"],
    },
  },
});

export function cn(...inputs: ClassValue[]): string {
  return merge(clsx(inputs));
}
