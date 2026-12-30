// The exports of `rt:content` as its contract declares them.

import type { Duration } from "rt:time";
import type { Component } from "rt:ui";
import type { Validator } from "rt:validate";

export declare function defineCollection<T>(options: { dir: string; format: "md" | "mdx" | "json" | "yaml"; schema?: Validator<T> }): Collection<T>;

export declare class Collection<T> {
  all(): readonly Entry<T>[];
  get(slug: string): Entry<T> | undefined;
}

export interface Entry<T> { slug: string; data: T; body: Component<object>; headings: { depth: i32; text: string; id: string }[]; readingTime: Duration }

export interface MdxComponents { a?: Component<object>; code?: Component<object>; h1?: Component<object> }
