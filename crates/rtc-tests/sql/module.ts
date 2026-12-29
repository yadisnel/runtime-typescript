// The tags of `rt:sql` as `specs/036-rt-sql-and-drivers/contracts/api-rt-sql.md` declares them.
export type SqlValue = string | number | boolean | null | SqlFragment;
export declare class SqlFragment {
  private constructor();
  private text: string;
}
export declare class SqlQuery<Row> {
  private constructor();
  one(): Promise<Row>;
}
export interface SqlTag {
  <Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row>;
  id(name: string): SqlFragment;
  join(parts: SqlFragment[], separator: SqlFragment): SqlFragment;
  fragment(strings: TemplateStringsArray, ...values: SqlValue[]): SqlFragment;
  values<T extends object>(rows: T[], columns: (keyof T & string)[]): SqlFragment;
  in<T extends SqlValue>(values: T[]): SqlFragment;
}
export declare const sql: SqlTag;
export declare class Database {
  sql<Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row>;
}
export declare class Transaction {
  sql<Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row>;
}
export declare function database(name?: string): Database;
export declare function transaction<T>(f: (tx: Transaction) => Promise<T>): Promise<T>;
