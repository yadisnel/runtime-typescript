// divergence: JD-033
// An optional property holds no `undefined`.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

interface Named {
  name?: string;
}

function give<K extends keyof Named>(object: Named, key: K, value: Named[K]): void {
  object[key] = value;
}

export function run(): string {
  const named: Named = {};
  return `${told(() => give(named, "name", undefined))} ${"name" in named}`;
}

console.log(run());
