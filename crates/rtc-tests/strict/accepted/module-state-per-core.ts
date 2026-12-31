// milestone: M1
// The bindings of a module are made once in each core, in the order of the modules, before its first request; the
// table is one for all of them. The program has the core of the process, and `e2e/programs/cores` runs with four.
const PLACES = [
  { name: "first", tries: 3 },
  { name: "second", tries: 5 },
] as const;

let requests = 0;
const seen = new Map<string, number>();
const started = begin();

function begin(): string {
  requests += 1;
  return `begun with ${requests}`;
}

function answer(): string {
  const place = PLACES[requests % PLACES.length];
  requests += 1;
  const name = place?.name ?? "";
  seen.set(name, (seen.get(name) ?? 0) + (place?.tries ?? 0));
  return `${requests} ${name}`;
}

console.log(started, requests);
console.log(answer(), answer(), answer());
console.log([...seen].map(([name, tries]) => `${name}=${tries}`).join(" "));
