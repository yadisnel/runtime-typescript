// A literal may be a value of an interface of the library when the program writes all of its methods, and what those are
// given may stay in it. No literal here has the methods of a `Set`, so one that is only read stays where it is made.
const kept: Error[] = [];
// The server calls it for each request.
export function fetch(): unknown {
  stop(literal());
  stop(new AbortController());
  return Response.json(count(new Set(["a", "b"])) + kept.length);
}
function literal(): AbortController {
  const signal = new AbortController().signal;
  return {
    signal,
    abort(reason?: Error): void {
      if (reason !== undefined) {
        kept.push(reason);
      }
    },
  };
}
function stop(controller: AbortController): void {
  controller.abort(new Error("late"));
}
function count(names: Set<string>): number {
  let total = 0;
  for (const name of names) {
    total += name.length;
  }
  return total;
}
export const add = { add: (n: number) => n };
