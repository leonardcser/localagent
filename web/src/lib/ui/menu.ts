/** Shared surface styles for dropdown menus, context menus and popovers. */
export const floatingSurface =
  "z-50 rounded-lg bg-raised shadow-float outline-none data-[state=open]:animate-[pop-in_120ms_var(--ease-out)]";

export const menuContent = `${floatingSurface} min-w-48 p-1`;
