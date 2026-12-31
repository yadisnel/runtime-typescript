// A box of a promise and one of what it gives are of one class, and an object of the library is no promise.
class Box<T> {
  readonly #value: T;

  constructor(value: T) {
    this.#value = value;
  }

  get same(): Box<T> {
    return new Box(this.#value);
  }

  get opened(): () => Promise<Box<Awaited<T>>> {
    const value = this.#value;
    return async () => new Box(await value);
  }

  holds(value: T): boolean {
    return this.#value === value;
  }
}

export async function run(): Promise<string> {
  const url = new URL("https://a.test/b");
  const wait = Promise.resolve(url);
  const box = new Box(wait);
  const opened = await box.same.opened();
  const again = await opened.opened();
  const failed = new Box(Promise.reject<Response>(new TypeError("no answer")));
  const why = await failed.opened().catch((error: unknown) => String(error));
  return [
    box.same.holds(wait),
    box.holds(Promise.resolve(url)),
    opened.holds(url),
    again.same.holds(url),
    again.holds(new URL(url)),
    typeof why === "string" ? why : "a box",
  ].join();
}
