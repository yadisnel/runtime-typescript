// The application in the browsers that people have, with JavaScript and without it.
import { expect, test, testServer } from "rt:test";
import { browser } from "rt:test/browser";
import { Duration } from "rt:time";

const TIMEOUT = { timeout: Duration.seconds(60) };

for (const engine of ["chromium", "firefox"] as const) {
  for (const javaScript of [true, false]) {
    test(
      `${engine}: somebody writes a task and a message, ${javaScript ? "with" : "without"} scripts`,
      async () => {
        const server = await testServer({ database: "memory" });
        const page = await (await browser({ engine, javaScript })).page();
        await page.goto("/sign-up");
        await page.getByLabel("Name").fill("Ada");
        await page.getByLabel("Email").fill("ada@example.com");
        await page.getByLabel("Password").fill("correct horse battery");
        await page.getByRole("button", { name: "Sign up" }).click();

        await page.getByRole("heading", { name: "Tasks" }).expect().toBeVisible();
        await page.getByLabel("What to do").fill("Read the notes");
        await page.getByRole("button", { name: "Add" }).click();
        await page.getByText("1 task").expect().toBeVisible();
        await page.getByRole("link", { name: "Read the notes" }).click();
        await page.getByLabel("What to do").expect().toHaveValue("Read the notes");
        await page.getByRole("button", { name: "Delete" }).click();
        await page.getByText("Nothing to do").expect().toBeVisible();

        await page.getByRole("link", { name: "Chat" }).click();
        await page.getByLabel("Your message").fill("Good morning");
        await page.getByRole("button", { name: "Send" }).click();
        await page.getByRole("listitem").expect().toHaveText("Ada Good morning");
        await server.close();
      },
      TIMEOUT,
    );
  }
}

for (const colorScheme of ["light", "dark"] as const) {
  test(
    `the pages in ${colorScheme} colours keep the rules of accessibility`,
    async () => {
      const server = await testServer({ database: "memory" });
      const window = await browser({ colorScheme });
      const broken = await Promise.all(["/", "/sign-in", "/sign-up"].map(async (path) => {
          const page = await window.page();
          await page.goto(path);
          const found = await page.accessibility();
          return found.map(({ rule, element }) => `${path} ${rule} ${element}`);
        }));
      expect(broken.flat().join("\n")).toBe("");
      await server.close();
    },
    TIMEOUT,
  );
}
