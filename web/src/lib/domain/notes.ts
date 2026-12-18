/** The id of a note's row on the Notes page. */
export const noteAnchor = (id: string) => `note-${id}`;

/** A note on the Notes page. */
export const noteHref = (id: string) => `/notes#${noteAnchor(id)}`;
