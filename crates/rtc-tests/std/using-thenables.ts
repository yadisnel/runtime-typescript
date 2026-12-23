// The disposal of `await using` waits for an object with a `then` as for a promise.
const log: string[] = [];

class Later implements PromiseLike<void> {
  constructor(private readonly fails: boolean) {}
  then<A = void, B = never>(
    done?: ((value: void) => A | PromiseLike<A>) | null,
    failed?: ((reason: unknown) => B | PromiseLike<B>) | null,
  ): PromiseLike<A | B> {
    log.push("then");
    return new Promise<void>((resolve, reject) => {
      void Promise.resolve().then(() => {
        log.push("settled");
        if (this.fails) {
          reject(new Error("late"));
        } else {
          resolve();
        }
      });
    }).then(done, failed);
  }
}

class Held {
  constructor(private readonly fails: boolean) {}
  [Symbol.asyncDispose](): PromiseLike<void> {
    log.push("dispose");
    return new Later(this.fails);
  }
}

async function use(fails: boolean): Promise<string> {
  try {
    await using held = new Held(fails);
    log.push(typeof held);
  } catch (error) {
    return error instanceof Error ? error.message : "other";
  }
  return "done";
}

export async function run(): Promise<string> {
  const first = await use(false);
  const second = await use(true);
  return `${first} ${second} [${log.join(" ")}]`;
}
