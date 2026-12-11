// milestone: M0
interface Base {
  id: number;
  name: string;
}

interface Extended extends Base {
  active: boolean;
}

function main(): void {
  const base: Base = { id: 1, name: "one" };
  const extended: Extended = { ...base, active: true };
  const renamed: Base = { ...base, name: "renamed" };
  console.log(extended.id, extended.name, extended.active);
  console.log(renamed.id, renamed.name, base.name);
}

main();
