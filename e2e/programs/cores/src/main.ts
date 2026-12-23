// The state of a module is of each core, and a read-only table is in the executable once (003 FR-016).

const PLACES = [
  { name: "the-table-that-every-core-reads", tries: 3 },
  { name: "another-row-of-the-table", tries: 5 },
] as const;

let requests = 0;

export default {
  fetch(): Response {
    requests += 1;
    const place = PLACES[requests % PLACES.length];
    return Response.json({ requests, name: place?.name ?? "", tries: place?.tries ?? 0 });
  },
};
