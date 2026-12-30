// What the code that the compiler writes for the content calls (069). No program imports it.
// @internal

import { json } from "../json/mod.ts";
import { Duration } from "../time/mod.ts";
import type { Component } from "../ui/mod.ts";
import { tryValidate, type ValidationError, type Validator } from "../validate/mod.ts";
import type { Metadata } from "../web/metadata.ts";
import type { Entry, Heading } from "./collection.ts";

export type { Entry } from "./collection.ts";

/** A file as the compiler read it. */
export interface File {
  readonly slug: string;
  readonly body: Component<object>;
  readonly headings: readonly Heading[];
  /** The time that it takes to read. */
  readonly millis: i32;
}

function linesOf(path: string, error: ValidationError): string[] {
  return error.issues.map((issue) => {
    const field = issue.path.slice(1).replaceAll("/", ".");
    return field === "" ? `${path}: ${issue.message}` : `${path}: ${field}: ${issue.message}`;
  });
}

/** The data of the files, which `text` has as pairs of a path and a value. It runs while the program is built. */
export function dataOf<T>(text: string, schema?: Validator<T>): T[] {
  const files = json.parse<[string, unknown][]>(text);
  const data: T[] = [];
  const problems: string[] = [];
  for (const [path, value] of files) {
    const result = schema === undefined ? tryValidate<T>(value) : schema.tryValidate(value);
    if (result.ok) {
      data.push(result.value);
    } else {
      problems.push(...linesOf(path, result.error));
    }
  }
  if (problems.length > 0) {
    throw new TypeError(problems.join("\n"));
  }
  return data;
}

/** The entries of the files with their data, which is in the same order. */
export function entriesOf<T>(data: readonly T[], files: readonly File[]): readonly Entry<T>[] {
  return data.flatMap((one, at) => {
    const file = files[at];
    if (file === undefined) {
      return [];
    }
    const { slug, body, headings, millis } = file;
    return [{ slug, data: one, body, headings, readingTime: Duration.millis(millis) }];
  });
}

/** The metadata that the head of a page says. It runs while the program is built. */
export function metadataOf(text: string): Metadata {
  const [metadata] = dataOf<Metadata>(text);
  return metadata ?? {};
}

/** The component that writes an element, which the folder of the text has. */
export function given<P>(component: Component<P> | undefined): Component<P> {
  if (component === undefined) {
    throw new TypeError("a component of mdx-components.tsx is undefined");
  }
  return component;
}
