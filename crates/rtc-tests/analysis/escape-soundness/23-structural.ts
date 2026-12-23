// Reached through a type that an array fits as well as a class: the member called may be the library's.
interface Listed {
  at(index: number): { n: number } | undefined;
}
class Own {
  at(index: number): { n: number } | undefined {
    return index > 0 ? { n: index } : undefined;
  }
}
let kept: { n: number } | undefined;
function first(list: Listed): { n: number } | undefined {
  return list.at(0);
}
// The server calls it for each request.
export function fetch(): number {
  kept = first([{ n: 1 }]);
  kept = first(new Own());
  return kept === undefined ? 0 : kept.n;
}
