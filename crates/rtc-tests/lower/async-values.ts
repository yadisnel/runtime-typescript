// What is live across an `await` keeps its value: locals, parameters, captured variables, `this`, and those of a loop.
interface Point {
  x: number;
  y?: number;
}

class Counter {
  total = 0;
  constructor(readonly step: number) {}
  async add(times: number): Promise<number> {
    for (let i = 0; i < times; i++) {
      this.total += await this.next(i);
    }
    return this.total;
  }
  private async next(i: number): Promise<number> {
    return this.step * i;
  }
  static async make(step: number): Promise<Counter> {
    await null;
    return new Counter(step);
  }
}

async function nothing(): Promise<void> {}

async function maybe(value: number | Promise<number>): Promise<number> {
  return (await value) + 1;
}

async function either(flag: boolean): Promise<string | number> {
  await nothing();
  if (flag) {
    return "text";
  }
  return 5;
}

async function sum(points: Point[], scale = 2, ...more: number[]): Promise<number> {
  let total = 0;
  const add = async (value: number): Promise<void> => {
    await nothing();
    total += value * scale;
  };
  for (const point of points) {
    const { x, y = 10 } = point;
    await add(x);
    await add(y);
  }
  for (const value of more) {
    await add(value);
  }
  return total;
}

async function nested(depth: number): Promise<string> {
  const name = `<${depth}>`;
  const inside = depth > 0 ? await nested(depth - 1) : "";
  return name + inside + name;
}

async function named(name: string): Promise<Point & { name: string }> {
  await null;
  return { x: name.length, name };
}

// The list, the tuple and the object are made before the waits that give what they hold.
async function gathered(): Promise<string> {
  const list = [await named("a"), await named("bc")];
  const pair: [string, { name: string }] = [(await named("d")).name, await named("e")];
  const held = { first: await named("f"), second: `${(await named("ghi")).x}` };
  list[0] = await named("jkl");
  return `${list.map((point) => point.name).join()} ${pair[0]}${pair[1].name} ${held.first.name}${held.second}`;
}

export async function run(): Promise<string> {
  const counter = await Counter.make(3);
  const out: string[] = [];
  out.push(`${await counter.add(4)} ${counter.total}`);
  out.push(`${await maybe(1)} ${await maybe(maybe(40))}`);
  out.push(`${await either(true)} ${await either(false)}`);
  out.push(`${await sum([{ x: 1 }, { x: 2, y: 3 }])} ${await sum([], 3, 1, 2)}`);
  out.push(await nested(2));
  const kept = (await maybe(5)) * 100 + (await maybe(maybe(6)));
  out.push(`${kept}`);
  out.push(await gathered());
  return out.join(" | ");
}
