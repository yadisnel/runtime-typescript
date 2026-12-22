// Stored into a module binding, directly or inside what one holds, with everything it references.
interface Entry {
  key: string;
  parts: number[];
}
let last: Entry | undefined;
const cache = new Map<string, Entry>();
export default {
  fetch(): number {
    const parts = [1, 2];
    const entry: Entry = { key: "a", parts };
    cache.set(entry.key, entry);
    const scratch = [3];
    last = { key: "b" + String(scratch.length), parts: [4] };
    return last === undefined ? 0 : scratch.length;
  },
};
