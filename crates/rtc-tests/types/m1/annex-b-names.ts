// An object type may use the name of a member that strings have for old web pages, such as the `sub` of a token.
interface Person {
  sub: string;
}

interface Marker {
  sub: () => string;
}

declare const text: string;

const person: Person = { sub: "7" };
const marker: Marker = text;
const wrong: Person = text;

export const shown = [person.sub, marker, wrong];
