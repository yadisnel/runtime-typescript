export async function each(ids: number[], get: (id: number) => Promise<string>): Promise<string[]> {
  const out: string[] = [];
  for (const id of ids) {
    out.push(await get(id)); // finds lint::await-in-loop
  }
  for (let at = 0; at < ids.length; at++) {
    const text = await get(at); // finds lint::await-in-loop
    out.push(text);
  }
  for (const id of ids) {
    for (const other of ids) {
      out.push(await get(id + other)); // finds lint::await-in-loop
    }
  }
  for (const id of ids) {
    switch (await get(id)) { // finds lint::await-in-loop
      case "":
        break;
      default:
        out.push("one");
    }
  }
  return out;
}
