// divergence: JD-148
// An optional field without a value is absent until the program writes it.

class Shown {
  size = 1;
  name?: string;
}

function told(shown: Shown): string {
  return `${"name" in shown} ${Object.keys(shown).join()}`;
}

export function run(): string {
  const shown = new Shown();
  const before = told(shown);
  shown.name = "a";
  return `${before};${told(shown)}`;
}

console.log(run());
