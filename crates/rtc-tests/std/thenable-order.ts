// The microtasks that an object with a `then` takes, beside those of a chain of promises.
class Later implements PromiseLike<string> {
  constructor(private readonly name: string, private readonly log: string[]) {}

  then<U = string, E = never>(
    ok?: ((value: string) => U | PromiseLike<U>) | null,
    _bad?: ((reason: unknown) => E | PromiseLike<E>) | null,
  ): PromiseLike<U | E> {
    this.log.push(`then ${this.name}`);
    const name = this.name;
    return new Promise<U>((resolve) => {
      if (ok) {
        resolve(ok(name));
      }
    });
  }
}

async function ticks(log: string[], count: number): Promise<void> {
  for (let i = 1; i <= count; i++) {
    await undefined;
    log.push(`${i}`);
  }
}

async function awaits(log: string[]): Promise<void> {
  log.push(await new Later("await", log));
}

async function returns(log: string[]): Promise<string> {
  return new Later("return", log);
}

async function follows(log: string[]): Promise<void> {
  log.push(await returns(log));
}

async function measured(work: (log: string[]) => void): Promise<string> {
  const log: string[] = [];
  const counted = ticks(log, 6);
  work(log);
  log.push("sync");
  await counted;
  await ticks([], 4);
  return log.join(" ");
}

export async function run(): Promise<string> {
  const lines = [
    await measured((log) => void awaits(log)),
    await measured((log) => void follows(log)),
    await measured((log) => void Promise.resolve(new Later("resolve", log)).then((name) => log.push(name))),
    await measured((log) =>
      void new Promise<string>((resolve) => resolve(new Later("new", log))).then((name) => log.push(name))
    ),
    await measured((log) =>
      void Promise.resolve(0).then(() => new Later("result", log)).then((name) => log.push(name))
    ),
    await measured((log) => void Promise.all([new Later("all", log), "x"]).then((all) => log.push(`${all[0]},${all[1]}`))),
    await measured((log) => void Promise.race([new Later("race", log)]).then((name) => log.push(name))),
  ];
  return lines.join(" | ");
}
