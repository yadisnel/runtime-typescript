// The first scenario of 008: an array built, mapped and answered stays in the arena.
// The server calls it for each request.
export function fetch(): unknown {
  const items = [1, 2, 3];
  const rows = items.map((n) => ({ id: n, name: `row ${n}` }));
  return Response.json(rows);
}
