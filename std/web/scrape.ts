// What answers at the paths that the server asks the program about. `rt:metrics`, which an application has unless
// `observability.metrics` is off, puts its function here (053 FR-007), and so do the scheduled jobs (044 FR-022) and the
// settings (039 FR-003).

interface Scrape {
  /** The metrics, in the text format of Prometheus. */
  collect: (() => Promise<string>) | undefined;
  /** The jobs, in JSON. */
  jobs: (() => Promise<string>) | undefined;
  /** The settings, in JSON, without the secrets. */
  config: (() => Promise<string>) | undefined;
}

export const scrape: Scrape = { collect: undefined, jobs: undefined, config: undefined };
