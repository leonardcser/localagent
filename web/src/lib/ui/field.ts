import { getContext, setContext } from "svelte";

const key = Symbol("field");

/** Gives the controls inside a Field the id its label points to. */
export function provideFieldId(id: string) {
  setContext(key, id);
}

/** The id of the enclosing Field's label target, if any. */
export function fieldId(): string | undefined {
  return getContext(key);
}
