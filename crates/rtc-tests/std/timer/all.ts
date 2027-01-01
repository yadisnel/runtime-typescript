import {
  deadline,
  debounce,
  type Debounced,
  interval,
  retry,
  sleep,
  throttle,
  timeout,
  TimeoutError,
  withTimeout,
} from "rt:timer";

const lines: string[] = [];

function text(error: unknown): string {
  return error instanceof Error
    ? `${error.name} ${error.code ?? "-"} ${error.message}`
    : "no error";
}

async function noted(name: string, task: Promise<unknown>): Promise<void> {
  try {
    lines.push(`${name} ${String(await task)}`);
  } catch (error) {
    lines.push(`${name} ${text(error)}`);
  }
}

async function after<T>(delay: i64, value: T): Promise<T> {
  await sleep(delay);
  return value;
}

async function sleeps(): Promise<void> {
  const order: number[] = [];
  const add = async (delay: i64, place: number): Promise<void> => {
    await sleep(delay);
    order.push(place);
  };
  await Promise.all([add(60, 3), add(30, 2), add(0, 1), add(-5, 1)]);
  lines.push(`order ${order.join(" ")}`);
  const stop = new AbortController();
  const waiting = noted("sleep", sleep(1_000_000, stop.signal));
  await sleep(10);
  stop.abort(new Error("woken"));
  await waiting;
  await noted("sleep late", sleep(0, stop.signal));
}

async function timeouts(): Promise<void> {
  await noted("in time", timeout(after(10, "value"), 200));
  await noted("late", timeout(after(200, "value"), 20));
  await noted("own error", timeout(Promise.reject(new Error("mine")), 50));
  let seen: unknown = undefined;
  await noted("with", withTimeout(20, async (signal) => {
    try {
      await sleep(1_000_000, signal);
    } catch (error) {
      seen = error;
      throw error;
    }
  }));
  await sleep(5);
  lines.push(`the reason ${text(seen)} ${seen instanceof TimeoutError}`);
  await noted("with time", withTimeout(200, async (signal) => signal.aborted));
  const signal = deadline(20);
  try {
    await sleep(1_000_000, signal);
  } catch (error) {
    lines.push(
      `deadline ${error instanceof DOMException ? `${error.name} ${error.message}` : "other"}`,
    );
  }
}

async function ticks(): Promise<void> {
  const seen: i64[] = [];
  for await (const tick of interval(40)) {
    seen.push(tick);
    if (tick === 2) {
      // The tick 3 is lost, and 4 comes late.
      await sleep(100);
    }
    if (tick >= 6) {
      break;
    }
  }
  lines.push(`ticks ${seen.join(" ")}`);
  const stop = new AbortController();
  const all = async (): Promise<number> => {
    let count = 0;
    for await (const _tick of interval(20, stop.signal)) {
      count += 1;
      if (count === 2) {
        stop.abort(new Error("no more"));
      }
    }
    return count;
  };
  await noted("interval", all());
}

async function calls(): Promise<void> {
  const made: string[] = [];
  const later = debounce(
    (a: string, b: number) => {
      made.push(`${a}${b}`);
    },
    40,
  );
  later("a", 1);
  later("a", 2);
  await sleep(10);
  later("a", 3);
  lines.push(`waits ${made.join(" ")}.`);
  await sleep(90);
  later("b", 1);
  later.flush();
  later.flush();
  later("c", 1);
  later.cancel();
  await sleep(90);
  lines.push(`debounce ${made.join(" ")}`);
  const counted: number[] = [];
  const again: Debounced<[number]> = debounce(
    (n: number) => {
      counted.push(n);
      if (n < 3) {
        again(n + 1);
      }
    },
    20,
  );
  again(1);
  again.flush();
  lines.push(`flush ${counted.join(" ")}`);
  await sleep(120);
  lines.push(`and the calls that it made ${counted.join(" ")}`);
  const seen: number[] = [];
  const some = throttle(
    (n: number) => {
      seen.push(n);
    },
    50,
  );
  some(1);
  some(2);
  some(3);
  lines.push(`at once ${seen.join(" ")}`);
  await sleep(75);
  some(4);
  lines.push(`last ${seen.join(" ")}`);
  await sleep(150);
  some(5);
  some(6);
  some.cancel();
  some(7);
  some(8);
  await sleep(80);
  lines.push(`throttle ${seen.join(" ")}`);
}

async function retries(): Promise<void> {
  const tried: i32[] = [];
  const third = async (attempt: i32): Promise<string> => {
    tried.push(attempt);
    if (attempt < 3) {
      throw new Error(`attempt ${attempt}`);
    }
    return "done";
  };
  await noted("retry", retry(third));
  await noted("two", retry(third, { attempts: 2, backoff: "fixed" }));
  await noted("refused", retry(third, { retryIf: (error) => error.message !== "attempt 1" }));
  const stop = new AbortController();
  stop.abort(new Error("not now"));
  await noted("stopped", retry(third, { signal: stop.signal }));
  lines.push(`tried ${tried.join(" ")}`);
}

export async function run(): Promise<string> {
  await sleeps();
  await timeouts();
  await ticks();
  await calls();
  await retries();
  return lines.join("\n");
}
