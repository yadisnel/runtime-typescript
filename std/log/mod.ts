// `rt:log` (038): lines with a level, a message and its fields.

export { configureLog } from "./config.ts";
export type { LogLevel } from "./levels.ts";
export { log, Logger, logger } from "./logger.ts";
export type { LogFields } from "./logger.ts";
