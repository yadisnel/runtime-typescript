// The state of a function that suspends holds the environment it goes on with, so that of one whose promise nothing says
// when it ends is in the heap.
export default {
  async fetch(): Promise<number> {
    let count = 0;
    const arrow = async (): Promise<void> => {
      await undefined;
      count += 1;
    };
    const floating = arrow();
    async function named(): Promise<void> {
      await undefined;
      count += 1;
    }
    const other = named();
    const waited = async (): Promise<void> => {
      await undefined;
      count += 1;
    };
    await waited();
    const plain = (): number => count;
    const call = (work: () => Promise<void>): Promise<void> => work();
    const given = async (): Promise<void> => {
      await undefined;
      count += 1;
    };
    const through = call(given);
    await floating;
    await other;
    await through;
    return plain();
  },
};
