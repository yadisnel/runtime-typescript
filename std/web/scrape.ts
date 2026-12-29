// What answers at the path of the metrics (053 FR-007). `rt:metrics`, which an application has unless
// `observability.metrics` is off, puts its function here.

interface Scrape {
  collect: (() => Promise<string>) | undefined;
}

export const scrape: Scrape = { collect: undefined };
