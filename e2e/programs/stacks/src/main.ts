// Answers with the stack of an error thrown under a closure and an `await` (005 story 4).

function check(id: number): number {
  if (id > 2) {
    throw new RangeError(`no user ${id}`);
  }
  return id;
}

async function load(ids: number[]): Promise<number[]> {
  await Promise.resolve();
  return ids.map((id) => check(id));
}

export default {
  async fetch(): Promise<Response> {
    try {
      const users = await load([1, 2, 3]);
      return Response.json(users);
    } catch (error) {
      return new Response(error instanceof Error ? error.stack : "no error", { status: 500 });
    }
  },
};
