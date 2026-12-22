// A function kept in a field is called with its own signature, whatever the type the object is seen with asks for.
type Wide = { make: (n: number, text?: string) => number | string; name?: string };

const narrow = { make: () => 7 };
const middle = { make: (n: number) => n * 2, name: "middle" };
const texts = { make: (n: number, text?: string) => `${text ?? "none"}${n}` };

function through(value: Wide): string {
  return `${value.make(3)} ${value.make(4, "t")} ${value.name ?? "-"}`;
}

type Reader = { read?: (at: number) => string };
type Listener = { call: (text: string) => void };

function read(reader: Reader): string {
  return reader.read?.(2) ?? "unread";
}

function swapped(holder: { make: (n: number) => number }): number {
  const before = holder.make;
  holder.make = () => before(1) + 100;
  return holder.make(5);
}

export function run(): string {
  let heard = "";
  const listeners: Listener[] = [
    { call: (text) => void (heard += text) },
    { call: () => 5 },
    { call: (text: string | number) => `${text}` },
  ];
  for (const listener of listeners) listener.call("x");
  const wides: Wide[] = [narrow, middle, texts];
  let out = "";
  for (const wide of wides) out += `${through(wide)}\n`;
  out += `${narrow.make()} ${middle.make(5)} ${texts.make(6)}\n`;
  out += `${swapped(middle)} ${middle.make(1)} ${through(middle)}\n`;
  out += `${read({})} ${read({ read: () => "fixed" })} ${read({ read: (at) => `at ${at}` })}\n`;
  return out + heard;
}
