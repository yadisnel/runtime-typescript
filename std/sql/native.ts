// What `rt:sql` asks of the compiler and of the runtime (036). No program imports this file.

/** The address of the operations of `crates/rt-std-sql`. */
export declare function sqlModule(): i64;
/** The type and the name of each field of `Row`, a line each. The properties of `Classes` name the classes of a column. */
export declare function rowFields<Row, Classes>(): string;
/**
 * A row made of the values of its fields, in their order. The value of a list is its place in `lists`. `refuse` throws
 * for a column whose value is not of the type of its field.
 */
export declare function rowOf<Row, Classes, Cell>(
  cells: Cell[],
  lists: Cell[][],
  refuse: (column: string) => void,
): Row;
