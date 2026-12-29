// A write to an optional property where an object of another shape, which may have it with another type, may be too.
interface Link {
  name: string;
  next?: Link;
}

interface Step {
  name: string;
  next?: () => number;
}

function joined(from: Link, to: Link): string {
  from.next = to;
  return `${from.name} ${from.next.name}`;
}

export function run(): string {
  const step: Step = { name: "step", next: () => 7 };
  const bare: Step = { name: "bare" };
  const first: Link = { name: "first" };
  const second: Link = { name: "second", next: first };
  const lines = [joined(first, second), joined(second, second), `${step.next?.()} ${bare.next?.()}`];
  bare.next = () => 8;
  lines.push(`${bare.next()}`);
  return lines.join("\n");
}
