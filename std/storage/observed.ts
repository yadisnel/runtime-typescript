// The spans of `rt:storage` (053 FR-008).

import { inChild } from "../trace/child.ts";
import type { AttributeValue } from "../trace/span.ts";

/** Runs an operation of the bucket `name`, which is empty for a folder. No span has the keys, which may be private. */
export async function observed<T>(name: string, operation: string, run: () => Promise<T>): Promise<
  T
> {
  const isRemote = name !== "";
  const attributes: [string, AttributeValue][] = isRemote ? [["aws.s3.bucket", name]] : [];
  return await inChild(`storage.${operation}`, isRemote ? "client" : "internal", attributes, run);
}
