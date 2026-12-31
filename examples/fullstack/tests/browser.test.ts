// The application in the browsers that people have, with JavaScript and without it.
import { expect, test, testServer } from "rt:test";
import { browser, type Page } from "rt:test/browser";
import { Duration } from "rt:time";

import { posted } from "./post.ts";

const TIMEOUT = { timeout: Duration.seconds(60) };

async function signUp(page: Page, name: string): Promise<void> {
  await page.goto("/sign-up");
  await page.getByLabel("Name").fill(name);
  await page.getByLabel("Email").fill(`${name.toLowerCase()}@example.com`);
  await page.getByLabel("Password").fill("correct horse battery");
  await page.getByRole("button", { name: "Sign up" }).click();
  await page.getByRole("heading", { name: "Tasks" }).expect().toBeVisible();
}

async function say(page: Page, text: string): Promise<void> {
  await page.getByLabel("Your message").fill(text);
  await page.getByRole("button", { name: "Send" }).click();
}

for (const engine of ["chromium", "firefox"] as const) {
  for (const javaScript of [true, false]) {
    test(
      `${engine}: somebody writes a task and a message, ${javaScript ? "with" : "without"} scripts`,
      async () => {
        const server = await testServer({ database: "memory", env: posted() });
        const page = await (await browser({ engine, javaScript })).page();
        await signUp(page, "Ada");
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

for (const engine of ["chromium", "firefox"] as const) {
  test(
    `${engine}: a message comes to who is reading, without opening the page again`,
    async () => {
      const server = await testServer({ database: "memory", env: posted() });
      // Each browser keeps the cookies of one person.
      const reader = await (await browser({ engine })).page();
      await signUp(reader, "Grace");
      await reader.getByRole("link", { name: "Chat" }).click();
      const writer = await (await browser({ engine })).page();
      await signUp(writer, "Ada");
      await writer.getByRole("link", { name: "Chat" }).click();
      await say(writer, "Good morning");
      await reader.getByText(/^Ada Good morning$/).expect().toBeVisible();
      // The page of who writes loads again with the message.
      await writer.getByText(/^Ada Good morning$/).expect().toBeVisible();
      await say(writer, "Anybody there?");
      await reader.getByText(/^Ada Anybody there\?$/).expect().toBeVisible();
      await reader.getByRole("listitem").expect().toHaveCount(2);
      await server.close();
    },
    TIMEOUT,
  );

  test(
    `${engine}: a box says that a task is done, and the next page knows it`,
    async () => {
      const server = await testServer({ database: "memory", env: posted() });
      const page = await (await browser({ engine })).page();
      await signUp(page, "Ada");
      await page.getByLabel("What to do").fill("Read the notes");
      await page.getByRole("button", { name: "Add" }).click();
      await page.getByRole("checkbox", { name: "Done: Read the notes" }).click();
      await page.getByRole("listitem").expect().toHaveAttribute("class", "done");
      await page.getByRole("listitem").expect().toHaveAttribute("aria-busy", "false");
      await page.goto("/tasks");
      await page.getByRole("listitem").expect().toHaveAttribute("class", "done");
      await server.close();
    },
    TIMEOUT,
  );
}

for (const colorScheme of ["light", "dark"] as const) {
  test(
    `the pages in ${colorScheme} colours keep the rules of accessibility`,
    async () => {
      const server = await testServer({ database: "memory", env: posted() });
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
