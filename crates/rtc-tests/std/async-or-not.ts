// A function whose type lets it give a promise or a value may be `async` (009 FR-004).
interface Source {
  read(name: string): Promise<string> | string;
  sum(...parts: number[]): Promise<number | undefined> | number;
}

type Read = (name: string) => Promise<string> | string;

function waiting(prefix: string): Source {
  return {
    async read(name) {
      await Promise.resolve();
      return prefix + name;
    },
    async sum(...parts) {
      await Promise.resolve();
      return parts.length === 0 ? undefined : parts.reduce((a, b) => a + b, 0);
    },
  };
}

const plain: Source = {
  read: (name) => `plain ${name}`,
  sum: (...parts) => parts.length,
};

const failing: Read = async (name) => {
  await Promise.resolve();
  throw new RangeError(name);
};

function kind(value: Promise<string> | string): string {
  return value instanceof Promise ? "promise" : "text";
}

export async function run(): Promise<string> {
  const out: string[] = [];
  for (const source of [waiting("later "), plain]) {
    const read = source.read("a");
    out.push(kind(read), await read, `${await source.sum(1, 2, 3.5)} ${await source.sum()}`);
  }
  try {
    out.push(await failing("no"));
  } catch (error) {
    out.push(`${error}`);
  }
  return out.join("\n");
}
