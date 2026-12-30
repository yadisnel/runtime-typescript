import { schedule } from "rt:http";

let runs = 0;

schedule(
  "clean",
  "0 3 1 1 *",
  async () => {
    runs += 1;
    if (runs === 2) {
      throw new TypeError("broken");
    }
  },
  { timezone: "Europe/Madrid" },
);

export default { fetch: () => new Response(`${runs}`) };
