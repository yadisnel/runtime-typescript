export async function each(ids: number[], get: (id: number) => Promise<number>): Promise<number> {
  let cursor = 0;
  for (const id of ids) {
    cursor = await get(cursor + id);
  }
  for (const id of ids) {
    if ((await get(id)) > 3) {
      return id;
    }
  }
  for (const id of ids) {
    const one = await get(id);
    for (const other of ids) {
      if (one > other) {
        return other;
      }
    }
  }
  all: for (const id of ids) {
    const one = await get(id);
    for (const other of ids) {
      if (one > other) {
        break all;
      }
    }
  }
  for (const id of await Promise.all(ids.map((one) => get(one)))) {
    cursor += id;
  }
  while (cursor < 10) {
    cursor += await get(cursor);
  }
  const tasks: (() => Promise<number>)[] = [];
  for (const id of ids) {
    tasks.push(async () => await get(id));
  }
  await Promise.all(tasks.map((task) => task()));
  return cursor;
}
