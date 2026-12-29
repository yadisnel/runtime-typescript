// The exports of `rt:sql` as its contracts declare them, for the programs of the suites until `std/sql` exists.

import type { Bytes } from "rt:bytes";
import type { JsonValue } from "rt:json";
import type { decimal } from "rt:num";
import type { PlainDate, PlainDateTime, PlainTime, Timestamp } from "rt:time";

export declare function transaction<T>(f: (tx: Transaction) => Promise<T>, options?: { isolation?: "read committed" | "repeatable read" | "serializable"; readOnly?: boolean; retries?: i32 }): Promise<T>;

export declare function database(name?: string): Database;

export declare function useDatabase(db: Database, name?: string): void;

export declare function migrate(options?: { dir?: string; database?: string | Database; target?: string; dryRun?: boolean }): Promise<MigrationReport>;

export declare function migrationStatus(options?: { dir?: string; database?: string | Database }): Promise<MigrationInfo[]>;

export declare class SqlError extends Error { code: string; sqlState?: string; constraint?: string; detail?: string; position?: i32 }

export type SqlValue = null | undefined | boolean | i32 | i64 | f64 | string | decimal | bigint | Bytes | Uint8Array | Date | Timestamp | PlainDate | PlainTime | PlainDateTime | JsonValue | SqlValue[] | SqlFragment;

export declare class SqlQuery<Row> {
  then<R, E = never>(ok: (rows: Row[]) => R, failed?: (error: unknown) => E): Promise<R | E>;
  one(): Promise<Row>;
  maybeOne(): Promise<Row | undefined>;
  exec(): Promise<{ rowsAffected: i64; lastInsertId?: i64 }>;
  stream(): AsyncIterable<Row>;
  on(db: Database | Transaction): SqlQuery<Row>;
}

export declare class Transaction {
  sql<Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row>;
  savepoint<T>(f: (tx: Transaction) => Promise<T>): Promise<T>;
}

export declare class Database {
  sql<Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row>;
  transaction<T>(f: (tx: Transaction) => Promise<T>, options?: TransactionOptions): Promise<T>;
  close(): Promise<void>;
  stats(): PoolStats;
}

export declare const sql: {
  <Row = void>(strings: TemplateStringsArray, ...values: SqlValue[]): SqlQuery<Row>;
  id(name: string): SqlFragment;
  join(parts: SqlFragment[], separator: SqlFragment): SqlFragment;
  fragment(strings: TemplateStringsArray, ...values: SqlValue[]): SqlFragment;
  values<T extends object>(rows: T[], columns: (keyof T & string)[]): SqlFragment;
  in<T extends SqlValue>(values: T[]): SqlFragment;
};

// What the contracts name and do not declare.

export interface SqlFragment { readonly text: string }
export interface TransactionOptions { isolation?: "read committed" | "repeatable read" | "serializable"; readOnly?: boolean; retries?: i32 }
export interface PoolStats { open: i32; idle: i32; waiting: i32; acquired: i64 }
export interface MigrationReport { applied: string[]; undone: string[] }
export interface MigrationInfo { name: string; applied: boolean }
