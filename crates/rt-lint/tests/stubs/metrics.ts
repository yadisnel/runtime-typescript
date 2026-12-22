type Labels = { user?: string; method?: string; path?: string; page?: string };
export interface Counter {
  inc(by?: number, labels?: Labels): void;
}
export interface Histogram {
  observe(value: number, labels?: Labels): void;
}
export declare function counter(name: string, help: string, options?: { labels?: readonly string[] }): Counter;
