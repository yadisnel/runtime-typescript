// The intersection of a type parameter and an interface, with an interface for the parameter.
interface Person {
  sub: string;
  name: string;
}

interface Claims {
  iss?: string;
  sub?: string;
  exp?: number;
}

interface Named {
  name: string;
}

function same<C>(value: C & Claims): C & Claims {
  return value;
}

async function later<C>(value: C & Claims): Promise<C & Claims> {
  return value;
}

export async function run(): Promise<string> {
  const now = same<Person>({ sub: "1", name: "Ana" });
  const { sub, name } = await later<Person>({ sub: "2", name: "Luis" });
  const apart = same<Named>({ name: "Eva", iss: "me" });
  return `${now.sub} ${now.name} ${sub} ${name} ${apart.name} ${apart.iss ?? "-"} ${apart.sub ?? "-"}`;
}
