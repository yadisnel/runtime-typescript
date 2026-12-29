// divergence: JD-026
// `Object.values` gives values of the declared types.

function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "no error";
  }
}

interface Named {
  name: string;
}

export function run(): string {
  const made = { name: "a", size: 1 };
  const named: Named = made;
  return told(() => Object.values(named).length);
}

console.log(run());
