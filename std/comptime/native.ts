// What `rt:comptime` asks of the runtime (015 `contracts/api-rt-comptime.md`).

/** What is at `path`: 0 the text of a file, 1 the names in a folder with a `/` between them, 2 the bytes in base64. */
export declare function comptimeRead(path: string, form: number): string;
