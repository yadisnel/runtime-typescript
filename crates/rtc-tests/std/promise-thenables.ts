// An object of the program with a `then` where a promise is taken.
class Later implements PromiseLike<number> {
  constructor(private readonly value: number) {}

  then<U = number, E = never>(
    ok?: ((value: number) => U | PromiseLike<U>) | null,
    _err?: ((reason: unknown) => E | PromiseLike<E>) | null,
  ): PromiseLike<U | E> {
    const value = this.value;
    return new Promise<U>((resolve) => {
      if (ok) {
        resolve(ok(value));
      }
    });
  }
}

export async function run(): Promise<string> {
  const one = await new Later(1);
  const two = await Promise.resolve(new Later(2));
  const three = await Promise.resolve(0).then(() => new Later(3));
  const all = await Promise.all([new Later(4), 5]);
  return `${one} ${two} ${three} ${all[0]} ${all[1]}`;
}
