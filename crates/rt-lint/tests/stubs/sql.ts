export declare class SqlFragment {
  readonly text: string;
}
type SqlValue = number | string | SqlFragment;
export declare class SqlQuery<Row> {
  then<R>(ok: (rows: Row[]) => R): Promise<R>;
}
interface Sql {
  <Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row>;
  id(name: string): SqlFragment;
  join(parts: SqlFragment[], separator: SqlFragment): SqlFragment;
  fragment(strings: TemplateStringsArray, ...values: SqlValue[]): SqlFragment;
  in<T>(values: T[]): SqlFragment;
}
export declare const sql: Sql;
export declare const db: { sql: Sql };
