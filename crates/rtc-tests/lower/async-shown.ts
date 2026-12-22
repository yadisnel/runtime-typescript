// A promise used where one of a wider value is asked for is the same promise, and its value has the form of the place.
interface Named {
  name: string;
}
class Person implements Named {
  name: string;
  constructor(name: string) {
    this.name = name;
  }
}

async function count(): Promise<number> {
  await undefined;
  return 7;
}

async function person(name: string): Promise<Person> {
  return new Person(name);
}

async function nothing(): Promise<undefined> {
  return undefined;
}

async function fails(): Promise<never> {
  await undefined;
  throw new Error("never fulfilled");
}

/** The value goes through two types: `number`, `number | string` and `number | string | undefined`. */
function wider(of: Promise<number>): Promise<number | string> {
  return of;
}

function widest(of: Promise<number | string>): Promise<number | string | undefined> {
  return of;
}

function shown(value: number | string | undefined): string {
  if (typeof value === "string") {
    return "text " + value;
  }
  return value === undefined ? "none" : "number " + String(value + 1);
}

function named(which: number): Promise<Named> | Promise<string> {
  return which === 0 ? person("Ada") : words("plain");
}

async function words(text: string): Promise<string> {
  return text;
}

async function either(direct: boolean): Promise<string | number> {
  // The promise of the function follows one of another type.
  return direct ? words("followed") : count();
}

export async function run(): Promise<string> {
  const made = count();
  const wide = wider(made);
  const all: Promise<number | string | undefined>[] = [
    widest(wide),
    widest(words("own")),
    nothing(),
    made,
  ];
  let out = String(widest(wide) === made) + "; ";
  for (const each of all) {
    out += shown(await each) + ", ";
  }
  const first = await named(0);
  out += typeof first === "string" ? first : first.name;
  const second = await named(1);
  out += " " + (typeof second === "string" ? second : second.name);
  out += "; " + shown(await either(true)) + ", " + shown(await either(false));
  const refused: Promise<string> = fails();
  try {
    out += await refused;
  } catch (error) {
    out += "; " + (error instanceof Error ? error.message : "another");
  }
  const maybe: string | Promise<number | string> = out.length > 5 ? wide : "text";
  out += "; " + shown(await maybe);
  return out;
}
