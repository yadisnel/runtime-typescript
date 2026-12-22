export declare class SqlQuery<Row> {
  then<R>(ok: (rows: Row[]) => R): Promise<R>;
}
export declare function sql<Row = void>(strings: TemplateStringsArray, ...values: number[]): SqlQuery<Row>;
export declare const db: { sql: typeof sql };
