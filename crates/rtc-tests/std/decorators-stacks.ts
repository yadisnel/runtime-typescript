// The frames of a class with decorators have the names and the lines that the program wrote.
function kept(_value: unknown, _context: DecoratorContext): void {}

function logged(
  method: (this: Shop, count: number) => number,
  _context: ClassMethodDecoratorContext<Shop, (this: Shop, count: number) => number>,
): (this: Shop, count: number) => number {
  return function logs(this: Shop, count: number): number {
    return method.call(this, count) + 1;
  };
}

function fail(what: string): number {
  throw new RangeError(what);
}

@kept
class Shop {
  @kept stock = 2;

  @kept
  sell(count: number): number {
    if (count > this.stock) {
      return fail("sell");
    }
    return this.stock - count;
  }

  @logged
  buy(count: number): number {
    return count > 1
      ? fail("buy")
      : count;
  }

  @kept
  get price(): number {
    return fail("price");
  }

  @kept
  static open(): number {
    return fail("open");
  }

  plain(): number {
    return this.sell(9);
  }
}

/** The names and the lines of the frames up to the one of this function. */
function frames(action: () => number): string {
  try {
    return String(action());
  } catch (error) {
    const stack = error instanceof Error ? (error.stack ?? "") : "";
    const parts = stack.split("\n").slice(1).map((line) => line.trim().slice("at ".length).split(" ("));
    const own = parts.slice(0, parts.findIndex(([name]) => name === "frames"));
    return own.map(([name, place]) => `${name} ${place?.split(":").at(-2)}`).join(", ");
  }
}

export function run(): string {
  const shop = new Shop();
  return [
    frames(() => shop.sell(1)),
    frames(() => shop.sell(3)),
    frames(() => shop.buy(1)),
    frames(() => shop.buy(2)),
    frames(() => shop.price),
    frames(() => Shop.open()),
    frames(() => shop.plain()),
  ].join("\n");
}
