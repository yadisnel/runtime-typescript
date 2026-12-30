// The collections of content (069 FR-001): the files of a folder, read and checked when the program is built.
import type { Duration } from "../time/mod.ts";
import type { Component } from "../ui/mod.ts";
import type { Validator } from "../validate/mod.ts";

/** A heading of a text, with the `id` that it has in the page. */
export interface Heading {
  /** From 1 to 6. */
  readonly depth: i32;
  readonly text: string;
  readonly id: string;
}

/** A file of a collection. */
export interface Entry<T> {
  /** Its path in the folder of the collection, without its extension: `2026/first-post`. */
  readonly slug: string;
  /** What its head says, or the whole file when it is JSON or YAML. */
  readonly data: T;
  /** The component of its text. A file of JSON or YAML has no text, and its component writes nothing. */
  readonly body: Component<object>;
  readonly headings: readonly Heading[];
  /** How long it takes to read, at 200 words per minute. */
  readonly readingTime: Duration;
}

/** What a collection is. `rt` reads it in the call, so each option is written there. */
export interface CollectionOptions<T> {
  /** The folder of the files, from that of the project. */
  readonly dir: string;
  readonly format: "md" | "mdx" | "json" | "yaml";
  /** What checks the data in place of the validator of `T`. */
  readonly schema?: Validator<T>;
}

/**
 * The files of a folder with the data of each one.
 * @example
 * ```ts
 * interface Post { title: string }
 * function titles(posts: Collection<Post>): string[] {
 *   return posts.all().map((post) => post.data.title);
 * }
 * ```
 */
export class Collection<T> {
  readonly #entries: readonly Entry<T>[];

  constructor(entries: readonly Entry<T>[]) {
    this.#entries = entries;
  }

  /** Every file, in the order of the slugs. */
  all(): readonly Entry<T>[] {
    return this.#entries;
  }

  /** The file with this slug. */
  get(slug: string): Entry<T> | undefined {
    return this.#entries.find((entry) => entry.slug === slug);
  }
}

/**
 * A collection with the files of a folder. A file whose data is not a `T` stops the build. The compiler writes `entries`.
 * @example
 * ```ts
 * interface Post { title: string; date: Date }
 * export const posts = defineCollection<Post>({ dir: "content/posts", format: "md" });
 * ```
 */
export function defineCollection<T>(
  options: CollectionOptions<T>,
  entries?: () => readonly Entry<T>[],
): Collection<T> {
  if (entries === undefined) {
    throw new TypeError(
      `rt has not read the files of ${options.dir}: call defineCollection by its name`,
    );
  }
  return new Collection(entries());
}
