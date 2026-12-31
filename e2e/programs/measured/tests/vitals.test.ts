// The Web Vitals of a page in each browser: a visitor waits for a click, sees the page move and leaves it.
import { metrics } from "rt:metrics";
import { expect, test, testServer } from "rt:test";
import { browser } from "rt:test/browser";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

const TIMEOUT = { timeout: Duration.seconds(60) };
const STEP = Duration.millis(50);
/** How long the page keeps the thread after a click, less what the browsers round. */
const BUSY_SECONDS = 0.18;
/** The browser rounds its times and the metrics add them up. */
const ROUNDING = 0.001;

interface Vital {
  count: number;
  sum: number;
}

/** What the metrics have of `/slow`: the numbers of each browser add up. */
async function vital(name: string): Promise<Vital> {
  const lines = (await metrics.collect()).split("\n");
  const numberOf = (part: string): number => {
    const start = `rt_web_vitals_${name}_${part}{route="/slow"} `;
    return Number(lines.find((line) => line.startsWith(start))?.slice(start.length) ?? "0");
  };
  return { count: numberOf("count"), sum: numberOf("sum") };
}

async function vitals(): Promise<Record<"lcp" | "inp" | "cls" | "fcp" | "ttfb", Vital>> {
  return {
    lcp: await vital("lcp_seconds"),
    inp: await vital("inp_seconds"),
    cls: await vital("cls"),
    fcp: await vital("fcp_seconds"),
    ttfb: await vital("ttfb_seconds"),
  };
}

for (const engine of ["chromium", "firefox"] as const) {
  test(
    `${engine}: a page sends its vitals when somebody leaves it`,
    async () => {
      const server = await testServer();
      const page = await (await browser({ engine })).page();
      const before = await vitals();
      await page.goto("/slow");
      await page.getByRole("status").expect().toHaveText("moved");
      await page.getByRole("button", { name: "Count" }).click();
      await page.getByRole("status").expect().toHaveText("counted");
      const trace = (await page.trace()).toText();
      const measures = (type: string): boolean => trace.includes(`"measures ${type}"`);
      expect((await vitals()).ttfb.count).toBe(before.ttfb.count);

      await page.goto("/next");
      while ((await vitals()).ttfb.count === before.ttfb.count) {
        await sleep(STEP);
      }
      const after = await vitals();
      const sent = (name: "lcp" | "inp" | "cls" | "fcp" | "ttfb"): Vital => ({
        count: after[name].count - before[name].count,
        sum: after[name].sum - before[name].sum,
      });
      const [lcp, inp, cls] = [sent("lcp"), sent("inp"), sent("cls")];
      const [fcp, ttfb] = [sent("fcp"), sent("ttfb")];
      expect([ttfb.count, fcp.count]).toEqual([1, 1]);
      expect(ttfb.sum).toBeGreaterThan(0);
      expect(fcp.sum).toBeGreaterThan(ttfb.sum - ROUNDING);
      // A browser sends only what it measures, and Chromium measures everything.
      const known = [
        measures("largest-contentful-paint"),
        measures("event") && measures("interactionId"),
        measures("layout-shift"),
      ];
      expect([lcp.count, inp.count, cls.count]).toEqual(known.map(Number));
      if (engine === "chromium") {
        expect(known).toEqual([true, true, true]);
      }
      const [hasLcp = false, hasInp = false, hasCls = false] = known;
      if (hasLcp) {
        expect(lcp.sum).toBeGreaterThan(fcp.sum - ROUNDING);
      }
      if (hasInp) {
        expect(inp.sum).toBeGreaterThan(BUSY_SECONDS);
      }
      if (hasCls) {
        expect(cls.sum).toBeGreaterThan(0);
      }
      await server.close();
    },
    TIMEOUT,
  );
}
