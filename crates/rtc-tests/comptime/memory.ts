// @threw: out of memory
function grow(): string[] {
  const all: string[] = [];
  while (true) all.push(`${all.length} of many`);
}

export const values = comptime(() => grow());
