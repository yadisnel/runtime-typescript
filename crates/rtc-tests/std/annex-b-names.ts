// Objects whose only members have the names that strings have for old web pages.
interface Person {
  sub: string;
}

interface Page {
  link?: string;
  big: number;
}

export function run(): string {
  const person: Person = { sub: "7" };
  const { sub } = person;
  const page: Page = { big: 2 };
  return `${sub} ${person.sub.length} ${page.link} ${page.big + 1}`;
}
