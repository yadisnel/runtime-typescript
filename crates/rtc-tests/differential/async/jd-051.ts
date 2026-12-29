// divergence: JD-051
// A promise takes the place of an object with a `then`.

class Own implements PromiseLike<number> {
  then<A = number, B = never>(
    done?: ((value: number) => A | PromiseLike<A>) | null,
    failed?: ((reason: unknown) => B | PromiseLike<B>) | null,
  ): PromiseLike<A | B> {
    return Promise.resolve(1).then(done, failed);
  }
}

function isIt(held: PromiseLike<number>, own: unknown): boolean {
  return held === own;
}

export function run(): string {
  const own = new Own();
  return String(isIt(own, own));
}

console.log(run());
