/** Shared surface styles for dropdown menus, context menus and popovers. */
export const floatingSurface =
  "z-50 rounded-lg bg-raised shadow-float outline-none data-[state=open]:animate-[pop-in_120ms_var(--ease-out)]";

export const menuContent = `${floatingSurface} min-w-48 p-1`;

/** A row of a dropdown or context menu. */
export const menuItem =
  "flex h-ctl-sm select-none items-center gap-2 rounded-sm px-2 text-base outline-none data-[highlighted]:bg-selected data-[disabled]:opacity-40 touch:h-ctl-md";

/** The label over a group of items. */
export const menuHeading =
  "px-2 pt-1.5 pb-1 text-xs font-medium text-fg-subtle";
