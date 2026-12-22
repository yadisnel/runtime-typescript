// An object literal with a function among the arguments of an overloaded call: each signature types it.
interface Source<T> {
  kind?: "text";
  start(queue: { push(value: T): void }): void;
}
interface Bytes {
  kind: "bytes";
  start(queue: { push(value: number): void }): void;
}
declare function open(source: Bytes): "bytes";
declare function open<T = string>(source: Source<T>): T;
export const bytes: "text" = open({
  kind: "bytes",
  start(queue) {
    queue.push("a");
  },
});
export const text: number = open<string>({
  start: (queue) => {
    queue.push(1);
  },
});
export const nested: number = open<string>({
  kind: "text",
  start(queue) {
    queue.push("a");
  },
});
declare function on(event: "open", options: { run: { (value: string): void } }): void;
declare function on(event: "close", options: { run: { (value: number): void } }): void;
on("close", {
  run(value) {
    const wrong: string = value;
  },
});
on("open", { run: (value) => value.length });
