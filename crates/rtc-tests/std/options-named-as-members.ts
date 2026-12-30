// Properties with the names of the members of a string or a number that are no functions: no primitive is such an object.
interface Trimmed {
  trim?: boolean;
  quote?: string;
}

interface Fixed {
  toFixed?: number;
}

interface Sliced {
  slice?: (start: number) => string;
}

function trimmed(options: Trimmed): string {
  return `${options.trim ?? false} ${options.quote ?? "none"}`;
}

function fixed(options: Fixed): number {
  return options.toFixed ?? 2;
}

function sliced(value: Sliced): string {
  return value.slice?.(1) ?? "none";
}

export function run(): string {
  const texts = [trimmed({ trim: true }), trimmed({ quote: "'" }), `${fixed({})} ${fixed({ toFixed: 3 })}`];
  return [...texts, sliced("text"), sliced({})].join(", ");
}
