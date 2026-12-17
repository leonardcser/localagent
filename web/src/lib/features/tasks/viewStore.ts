import {
  isDefaultView,
  parseView,
  type ViewOptions,
} from "#lib/domain/taskView.ts";

// Grouping, sort and filter, remembered per page (a view preference, not a
// selection).

const storageKey = (page: string) => `tasks-filter:${page}`;

export function loadView(page: string, defaults: ViewOptions): ViewOptions {
  return parseView(localStorage.getItem(storageKey(page)), defaults);
}

export function saveView(
  page: string,
  view: ViewOptions,
  defaults: ViewOptions,
) {
  if (isDefaultView(view, defaults)) localStorage.removeItem(storageKey(page));
  else localStorage.setItem(storageKey(page), JSON.stringify(view));
}
