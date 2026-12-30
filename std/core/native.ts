// What `rt:core` asks of the runtime (030). No program imports this file.

/** The number of the current core. */
export declare function coreId(): i32;
/** How many cores there are. */
export declare function coreCount(): i32;
/** Sends a copy of `list` and of all it reaches to `core` (`rt_core_send`). */
export declare function coreSend(list: (() => void)[], core: i32): (() => void)[];
/** The list that came first from another core, a `Made`. The objects with fields that it reaches are added to `made`. */
export declare function coreTake<Made, Part>(made: Part[]): Made;
/**
 * What came first: -2 for a list, the number of a core that has stopped, -3 once the modules of this one are initialized,
 * or -1 for nothing.
 */
export declare function coreNext(): i32;
/** Waits until something comes. */
export declare function coreWait(): Promise<void>;
/** Adds `more` to the answers that the core waits for: it does not end before they come. */
export declare function coreAsked(more: i32): void;
/** A number that two lists have in common when their elements are of one type. */
export declare function coreKind<T>(list: T[]): i32;
/** The same value, of a type that the caller has proved. */
export declare function retyped<T, U>(value: T): U;
/** The element at `place`, which is one of them. */
export declare function elementAt<T>(values: readonly T[], place: number): T;
/** Lets `task` run without anyone waiting for it: it settles another promise with its errors and never rejects. */
export declare function detached(task: Promise<void>): void;
/** The number of the running code (`rt_task_context`). */
export declare function taskContext(): i64;
/** Gives the running code another number, and gives the one it had. */
export declare function taskContextSet(context: i64): i64;
