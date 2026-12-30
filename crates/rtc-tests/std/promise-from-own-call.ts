// A promise that a function of the same module gives, awaited as one of a wider value.
type Reply = string | number | null;

interface Entry {
  readonly value: Reply;
}

async function text(at: number): Promise<string> {
  await null;
  return `text ${at}`;
}

async function entry(at: number): Promise<{ readonly value: number }> {
  await null;
  return { value: at };
}

function shown(reply: Reply): string {
  return `${typeof reply} ${String(reply)}`;
}

async function first(): Promise<string> {
  const pending: Promise<Reply> = text(1);
  return shown(await pending);
}

async function both(): Promise<string> {
  const all: Promise<Reply | Entry>[] = [text(2), entry(3)];
  const lines: string[] = [];
  for (const one of all) {
    const reply = await one;
    lines.push(reply !== null && typeof reply === "object" ? `entry ${shown(reply.value)}` : shown(reply));
  }
  return lines.join(", ");
}

export async function run(): Promise<string> {
  const again: Promise<Reply> = text(4);
  return [await first(), await both(), shown(await again)].join("\n");
}
