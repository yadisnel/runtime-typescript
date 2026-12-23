// A loop that goes from an object to the next one ends at the `null` that its update or its test assigns.
interface Link {
  name: string;
  next: Link | null;
}

const list: Link = { name: "a", next: { name: "b", next: { name: "c", next: null } } };

function updated(): string {
  let names = "";
  for (let link: Link | null = list; link !== null; link = link.next) {
    names += link.name;
  }
  return names;
}

function truthy(): string {
  let names = "";
  for (let link: Link | null = list; link; link = link.next) {
    names += link.name;
  }
  return names;
}

function counted(): number {
  let count = 0;
  for (let at: number | null = 1; at !== null; at = at > 3 ? null : at + 1) {
    count += at;
  }
  return count;
}

function tested(): string {
  let link: Link | null = list;
  let names = link.name;
  while ((link = link.next) !== null) {
    names += link.name;
  }
  return names;
}

function repeated(): string {
  let link: Link | null = list;
  let names = "";
  do {
    names += link.name;
    link = link.next;
  } while (link !== null);
  return names;
}

export function run(): string {
  return [updated(), truthy(), counted(), tested(), repeated()].join("\n");
}
