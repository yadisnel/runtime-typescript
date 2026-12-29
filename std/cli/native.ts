// What `rt:cli` asks of the process (039 `contracts/api-process.md`). No program imports this file.

/** The arguments of the process, without the name of the program. */
export declare function processArguments(): string[];
/** The name and the value of each variable of the environment, one after the other. */
export declare function processVariables(): string[];
/** Ends the process. */
export declare function processExit(code: i32): void;
/** Whether the stream 0, 1 or 2 is a terminal. */
export declare function terminalIs(stream: i64): boolean;
/** The columns of the terminal at a stream, or 0. */
export declare function terminalColumns(stream: i64): i64;
/** Writes to the standard output, or to the standard error for the stream 2. */
export declare function terminalWrite(stream: i64, text: string): void;
/** Waits for a line of the standard input, which `terminalLine` gives. */
export declare function terminalWait(isHidden: boolean): Promise<void>;
/** The line that came, with its end; empty at the end of the input. */
export declare function terminalLine(): string;
