// `null` in an optional property is a value, and the property is there.

interface Note {
  text?: string | null;
  next?: Note | null;
  list?: number[] | null;
}

function shown(note: Note): string {
  const { text, ...rest } = note;
  const entries = Object.entries(note).map(([name, value]) => `${name}=${JSON.stringify(value)}`);
  return [JSON.stringify(note), JSON.stringify({ ...note, id: 1 }), JSON.stringify(rest), String(text), ...entries]
    .join(" ");
}

export function run(): string {
  return [
    shown({}),
    shown({ text: null }),
    shown({ text: "t", next: null, list: null }),
    shown({ next: { text: null, next: { list: [1] } } }),
  ].join("\n");
}
