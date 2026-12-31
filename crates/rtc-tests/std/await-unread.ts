// An `await` whose value nobody reads takes any value: the promise of an `object` may be settled with a number.
const lines: string[] = [];

async function later(value: number): Promise<number> {
  await Promise.resolve();
  lines.push(`settled ${value}`);
  return value;
}

async function failing(): Promise<number> {
  await Promise.resolve();
  throw new RangeError("no");
}

async function waited(given: object | null): Promise<void> {
  await given;
  lines.push("after");
}

export async function run(): Promise<string> {
  await waited(later(1));
  await waited({ plain: true });
  await waited(null);
  const nothing: object = Promise.resolve();
  await nothing;
  (await nothing);
  try {
    await waited(failing());
  } catch (error) {
    lines.push(`${error}`);
  }
  return lines.join("\n");
}
