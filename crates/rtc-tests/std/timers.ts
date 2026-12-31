const lines: string[] = [];

class Counter {
  calls = 0;
  add(by: number): void {
    this.calls += by;
  }
}

function say(...parts: (string | number)[]): void {
  lines.push(parts.join(" "));
}

function order(): void {
  setTimeout(() => say("third"), 10);
  setTimeout(() => {
    say("first");
    queueMicrotask(() => say("microtask of the first"));
    setTimeout(() => say("set by the first"), 0);
  }, 5);
  setTimeout(() => say("second"), 5);
  const three = (what: string, count: string | number, last: string) => say(what, count, last);
  setTimeout(three, 20, "with", 2, "arguments");
  setTimeout((name: string, turn: number) => say(name, turn + 1), 21, "typed", 1);
  for (const delay of [-1, NaN, 0, 0.9, 1.9, 2 ** 31]) {
    setTimeout(() => say("short", `${delay}`), delay);
  }
  setTimeout(() => say("no delay"));
  queueMicrotask(() => say("microtask"));
  say("end of the code");
}

function cleared(): void {
  const gone = setTimeout(() => say("never"), 30);
  clearTimeout(gone);
  clearTimeout(gone);
  clearTimeout(undefined);
  clearTimeout(123456);
  const other = setTimeout(() => say("never either"), 31);
  setTimeout(() => clearTimeout(other), 30);
  say(gone < other ? "in order" : "out of order");
}

function intervals(): void {
  const counter = new Counter();
  const id = setInterval(
    (by: number) => {
      counter.add(by);
      say("interval", counter.calls);
      if (counter.calls === 6) {
        clearInterval(id);
      }
    },
    40,
    2,
  );
  let ticks = 0;
  const other = setInterval(() => {
    ticks += 1;
  }, 30);
  setTimeout(() => {
    clearInterval(other);
    say("ticks", ticks);
  }, 100);
}

export async function run(): Promise<string> {
  order();
  cleared();
  intervals();
  const start = performance.now();
  await new Promise<void>((done) => {
    setTimeout(done, 300);
  });
  say("the clock goes with the timers", `${performance.now() - start >= 299}`);
  return lines.join("\n");
}
