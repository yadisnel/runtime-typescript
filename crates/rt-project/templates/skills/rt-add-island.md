---
name: rt-add-island
description: Add a component that runs in the browser to a page of an rt project. Use it when the task asks for something that changes on the page without asking the server, such as a counter, a filter of a list or a panel that opens.
---

A page is written on the server and sends no JavaScript. A component inside `island` is written there too, and the browser
loads its code and follows what the person does. Its state is in signals: what reads one changes with it.

1. If `src/main.ts` exports an object with `fetch` by default, move what it answers to route files and take out that
   export. A project has either route files or a `fetch`, and `rt check` reports `route::two-applications` when it has both.

   ```ts src/main.ts
   export {};
   ```

2. Write the component in a file of its own, and export what `island` gives. A signal is a pair: the function that reads
   it and the one that writes it. Read it inside the JSX, where the value has to change.

   ```tsx src/components/Quantity.tsx
   import { island, type JSX, signal } from "rt:ui";

   interface QuantityProps {
     product: string;
     start: number;
   }

   function Stepper({ product, start }: QuantityProps): JSX.Element {
     const [count, setCount] = signal(start);
     return (
       <p>
         {product}: <output>{count()}</output>
         <button type="button" onClick={() => setCount(count() + 1)}>One more</button>
       </p>
     );
   }

   export const Quantity = island(Stepper);
   ```

3. Use it in a page as any other component. The server sends its props to the browser.

   ```tsx src/routes/index.tsx
   import type { JSX } from "rt:ui";

   import { Quantity } from "../components/Quantity.tsx";

   export default function Home(): JSX.Element {
     return (
       <html lang="en">
         <head><title>Tea</title></head>
         <body><Quantity product="Tea" start={1} /></body>
       </html>
     );
   }
   ```

4. Test what the server writes. This test takes the place of the one of the old `fetch`.

   ```ts tests/main.test.ts
   import { expect, test, testServer } from "rt:test";

   test("the page has the island with its first value", async () => {
     const server = await testServer();
     const page = await (await server.fetch("/")).text();
     expect(page.includes("<rt-island")).toBe(true);
     expect(page.includes("<output>1</output>")).toBe(true);
     await server.close();
   });
   ```

5. Check it before you run `rt test`. The tool `check` of `rt mcp` gives the same diagnostics as the first command.

   ```sh
   rt check
   rt lint --deny-warnings
   rt fmt --check src tests
   ```

## Conventions

- Make the island as small as what changes. The text around it stays on the server.
- The props travel in the page, so anybody can read them. They have data: a function or an object of a class of yours is an
  error of `rt check`.
- `effect` and `onMount` run only in the browser. Outside an island they are `ui::client-only`, and so is a handler such as
  `onClick`.
- `island(Stepper, { load: "visible" })` waits until the person sees it. The other values are `idle`, `interaction` and
  `never`, and `load` is the one by default.
- An island imports the functions of a `.server.ts` file and calls them with `useQuery` and `useAction`. Anything else of
  that file is `module::server-in-client`.
