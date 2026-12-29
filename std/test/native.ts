// What `rt:test` asks of the core (055 `contracts/api-test-process.md`). No program imports this file.

export declare function testSeed(seed: i64): void;
/** Stops the clock at a time in milliseconds since the epoch. */
export declare function testClockStart(time: i64): void;
export declare function testClockStop(): void;
/** Ends the first timer of the stopped clock up to a time, and says whether there was one. */
export declare function testClockStep(limit: i64): boolean;
export declare function testClockPending(): number;
/** Waits some milliseconds of the clock that nothing stops, and for every microtask that can run now. */
export declare function testWait(delay: i64): Promise<void>;
/** The places that the program has gone through, as `number:times number:times`; empty in a build without coverage. */
export declare function testCovered(): string;
/** The nanoseconds of a clock that nothing stops. */
export declare function testTime(): number;
/** Where each timer that is left was made, since the last call; it clears them. */
export declare function testTimers(): string[];
