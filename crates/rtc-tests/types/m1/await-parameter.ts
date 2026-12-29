// What awaiting a value of a type parameter gives.
async function settled<T>(value: T): Promise<Awaited<T>> {
  const given: Awaited<T> = await value;
  return given;
}

async function text<T extends string>(value: T): Promise<T> {
  const same: T = await value;
  return same;
}

async function either<T extends number | Promise<number>>(value: T): Promise<Awaited<T>> {
  return await value;
}

class Box<T> {
  readonly value: T;

  constructor(value: T) {
    this.value = value;
  }

  async opened(): Promise<Box<Awaited<T>>> {
    return new Box(await this.value);
  }
}

export async function run(): Promise<void> {
  const one: number = await settled(Promise.resolve(1));
  const two: string = await text("two");
  const three: number = await either(3);
  const four: number = (await new Box(Promise.resolve(4)).opened()).value;
  const wrong: string = await settled(Promise.resolve(1));
}
