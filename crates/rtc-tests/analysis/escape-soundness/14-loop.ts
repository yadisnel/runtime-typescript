// Made by a loop: two iterations may hold two of them, so the frame has no place for one.
interface Link {
  next: Link | undefined;
}
// The server calls it for each request.
export function fetch(): number {
  let previous: Link | undefined;
  let length = 0;
  for (let i = 0; i < 3; i++) {
    const link: Link = { next: previous };
    previous = link;
    length++;
  }
  const last = { next: previous };
  return last.next === undefined ? 0 : length;
}
