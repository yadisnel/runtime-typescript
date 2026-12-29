// What `rt:ffi` asks of the runtime (060 `contracts/ffi-calls.md`). No program imports this file.

import type { Handle } from "../bytes/native.ts";

/** Settled when the native job `job` ends, which begins now. */
export declare function ffiWait(job: i64): Promise<void>;
/** The bytes that a job that ended left; it throws the error of the native function. */
export declare function ffiFinish(job: i64): Handle;
export declare function bytesLength(bytes: Handle): number;
