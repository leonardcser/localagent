import { type Component, createContext } from "svelte";

/** What a page's header starts with: the way back, which the shell provides. */
export const [getPageBack, setPageBack] = createContext<Component>();
