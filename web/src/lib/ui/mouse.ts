import { MediaQuery } from "svelte/reactivity";

/** A wide screen with a mouse: menus open at the pointer, not as a sheet. */
export const mouse = new MediaQuery("(min-width: 900px) and (pointer: fine)");
