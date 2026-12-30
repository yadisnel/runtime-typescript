// `rt:cache` (037): the values that a core keeps in its memory.

export { LruCache, type LruOptions, type LruStats } from "./lru.ts";
export * as cache from "./per_core.ts";
