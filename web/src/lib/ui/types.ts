import type { Component } from "svelte";

/** A Lucide icon component (any component taking `class`). */
// biome-ignore lint/suspicious/noExplicitAny: Lucide components have wide prop types
export type IconComponent = Component<any>;

/** Control height, shared by every control so neighbours line up. */
export type ControlSize = "sm" | "md" | "lg";

export const controlHeight: Record<ControlSize, string> = {
  sm: "h-ctl-sm",
  md: "h-ctl-md",
  lg: "h-ctl-lg",
};

export const controlSquare: Record<ControlSize, string> = {
  sm: "size-ctl-sm",
  md: "size-ctl-md",
  lg: "size-ctl-lg",
};
