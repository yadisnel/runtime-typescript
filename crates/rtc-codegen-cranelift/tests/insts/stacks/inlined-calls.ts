// The function that throws and the method that calls it are inlined in development builds too: the stack has their
// frames, and the limit counts them.
function fail(n: number): number {
  if (n > 1) {
    throw new TypeError("no");
  }
  return n;
}

class Job {
  go(n: number): number {
    return fail(n) + 1;
  }
}

function stackAt(n: number): string {
  try {
    return `${new Job().go(n)}`;
  } catch (error) {
    return error instanceof Error ? (error.stack ?? "") : "not an error";
  }
}

export function run(): string {
  const first = stackAt(2);
  Error.stackTraceLimit = 2;
  const short = stackAt(3);
  Error.stackTraceLimit = 32;
  return `${first}\n${short}\n${stackAt(1)}`;
}
