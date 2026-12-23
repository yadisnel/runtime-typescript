// The functions that wait for the one that fails are in its stack, marked `async`, as in Node.
async function load(id: number): Promise<number> {
  if (id === 0) {
    throw new RangeError("at once");
  }
  await Promise.resolve();
  if (id > 1) {
    throw new RangeError(`no ${id}`);
  }
  return id;
}

async function next(id: number): Promise<number> {
  const found = await load(id);
  return found + 1;
}

class Page {
  async show(id: number): Promise<string> {
    const text = `${id}`;
    return text + (await next(id));
  }
}

/** The names and the lines of the frames, without what the module that runs the program in Node adds. */
function frames(error: unknown): string {
  const stack = error instanceof Error ? (error.stack ?? "") : "";
  const lines = stack.split("\n").slice(1).filter((line) => line.endsWith(")"));
  const parts = lines.map((line) => line.trim().slice("at ".length).split(" ("));
  return parts.map(([name, place]) => `${name?.replace("Module.", "")} ${place?.split(":").at(-2)}`).join(", ");
}

async function caught(id: number): Promise<string> {
  try {
    return await new Page().show(id);
  } catch (error) {
    return frames(error);
  }
}

// None of the two that wait for one promise is the caller.
async function shared(): Promise<string> {
  const one = load(3);
  const wait = async (): Promise<string> => {
    try {
      await one;
      return "none";
    } catch (error) {
      return frames(error);
    }
  };
  const [left, right] = await Promise.all([wait(), wait()]);
  return `${left} / ${right}`;
}

function made(error: Error): string {
  return frames(error);
}

async function after(): Promise<string> {
  await load(1);
  return made(new Error("made"));
}

export async function run(): Promise<string> {
  const lines = [await caught(1), await caught(2), await caught(0), await shared(), await after()];
  return lines.join("\n");
}
