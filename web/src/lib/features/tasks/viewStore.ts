import {
  isDefaultView,
  parseView,
  type ViewOptions,
} from "#lib/domain/taskView.ts";

// Sort and filter, remembered per page (a view preference, not a selection).

const storageKey = (page: string) => `tasks-filter:${page}`;

export function loadView(page: string): ViewOptions {
  return parseView(localStorage.getItem(storageKey(page)));
}

export function saveView(page: string, view: ViewOptions) {
  if (isDefaultView(view)) localStorage.removeItem(storageKey(page));
  else localStorage.setItem(storageKey(page), JSON.stringify(view));
}
