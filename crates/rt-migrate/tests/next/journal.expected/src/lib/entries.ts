export type Entry = { id: string; title: string; text: string; tags: string[] };

const ENTRIES: Entry[] = [
  { id: "first", title: "The first day", text: "It rained.", tags: ["rain"] },
  { id: "second", title: "The second day", text: "The sun came out.", tags: ["sun", "walk"] },
];

export async function allEntries(): Promise<Entry[]> {
  return ENTRIES;
}

export async function entryOf(id: string): Promise<Entry | undefined> {
  return ENTRIES.find((entry) => entry.id === id);
}

export async function addEntry(title: string, text: string): Promise<Entry> {
  const entry = { id: `entry-${ENTRIES.length + 1}`, title, text, tags: [] };
  ENTRIES.push(entry);
  return entry;
}
