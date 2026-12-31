// The time to find the route of a path among 1,000, with the function that the server calls and a tree as the compiler
// writes it. `expose.py` exports both. It prints the nanoseconds of a path in each round.
import { find, type Place, segmentsOf } from "rt:http";

const ROUNDS = 7;
const TIMES = 2_000;
const NANOSECONDS = 1_000_000;
const RESOURCES = 100;
/** What each resource has, with a path of each one: ten routes. */
const SHAPES: [string, string][] = [
  ["", ""],
  ["/new", "/new"],
  ["/search", "/search"],
  ["/:id", "/8412"],
  ["/:id/edit", "/8412/edit"],
  ["/:id/history", "/8412/history"],
  ["/:id/comments", "/8412/comments"],
  ["/:id/comments/:comment", "/8412/comments/77"],
  ["/:id/files/*path", "/8412/files/2026/december/report.pdf"],
  ["/export/:format", "/export/csv"],
];

/** A place of the tree while it grows. */
class Growing {
  route = -1;
  parameter = -1;
  rest = -1;
  readonly after = new Map<string, number>();
}

const growing = [new Growing()];

function added(): number {
  growing.push(new Growing());
  return growing.length - 1;
}

/** The place after `segment` of a pattern, from the place `at`. */
function next(at: number, segment: string): number {
  const place = growing[at] ?? new Growing();
  if (segment.startsWith(":")) {
    if (place.parameter === -1) {
      place.parameter = added();
    }
    return place.parameter;
  }
  const own = place.after.get(segment) ?? added();
  place.after.set(segment, own);
  return own;
}

function add(pattern: string, route: number): void {
  const [before = "", rest] = pattern.split("/*");
  let at = 0;
  for (const segment of before.slice(1).split("/")) {
    at = next(at, segment);
  }
  const place = growing[at] ?? new Growing();
  if (rest === undefined) {
    place.route = route;
  } else {
    place.rest = route;
  }
}

const paths: string[] = [];
for (let resource = 0; resource < RESOURCES; resource += 1) {
  for (const [pattern, path] of SHAPES) {
    add(`/resource-${resource}${pattern}`, paths.length);
    paths.push(`/resource-${resource}${path}`);
  }
}
const tree = growing.map((place): Place => {
  const fixed = [...place.after.keys()].sort();
  const after = fixed.map((segment) => place.after.get(segment) ?? -1);
  return {
    route: place.route,
    fixed,
    after,
    parameter: place.parameter,
    rest: place.rest,
    scope: -1,
  };
});

/** How many of the paths have their own route. */
function right(): number {
  let count = 0;
  for (let place = 0; place < paths.length; place += 1) {
    count += find(tree, segmentsOf(paths[place] ?? ""))?.route === place ? 1 : 0;
  }
  return count;
}

const rounds: number[] = [];
while (rounds.length < ROUNDS) {
  const begin = performance.now();
  let count = 0;
  for (let time = 0; time < TIMES; time += 1) {
    count += right();
  }
  rounds.push((performance.now() - begin) * NANOSECONDS / (TIMES * paths.length));
  if (count !== TIMES * paths.length) {
    throw new Error(`${count} paths have their route`);
  }
}
console.log(JSON.stringify({ routes: paths.length, find: rounds }));
