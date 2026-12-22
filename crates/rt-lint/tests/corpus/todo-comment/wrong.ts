// TODO: round it // finds lint::todo-comment
export const half = 1;
/* FIXME */ export const other = 2; // finds lint::todo-comment
export const last = 3; // see XXX below // finds lint::todo-comment
/**
 * The last one.
 * TODO: add more // finds lint::todo-comment
 */
export const more = 4;
