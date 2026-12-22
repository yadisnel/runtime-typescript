// The exports of `rt:log` as its contracts declare them, for the programs of the suites until `std/log` exists.

export declare const log: Logger;

export declare function logger(module: string): Logger;

export declare function configureLog(options: { format?: "json" | "text" | "pretty"; level?: string; output?: "stdout" | "stderr" | { file: string; rotate?: { maxBytes?: i64; keep?: i32 } }; redact?: string[]; sample?: Record<LogLevel, f64>; includeSource?: boolean }): void;

export type LogLevel = "trace" | "debug" | "info" | "warn" | "error" | "fatal";

export type LogFields = object;

export declare class Logger {
  trace(message: string, fields?: LogFields): void;
  debug(message: string, fields?: LogFields): void;
  info(message: string, fields?: LogFields): void;
  warn(message: string, fields?: LogFields): void;
  error(message: string, fields?: LogFields): void;
  fatal(message: string, fields?: LogFields): void;
  child(fields: LogFields, options?: { module?: string }): Logger;
  enabled(level: LogLevel): boolean;
  withLevel(level: LogLevel): Logger;
}

// What the contracts name and do not declare.

type LogValue = string | number | boolean | null | undefined | Error;
