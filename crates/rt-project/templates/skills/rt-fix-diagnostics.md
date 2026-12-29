---
name: rt-fix-diagnostics
description: Fix the errors and warnings that rt reports. Use it when `rt check`, `rt lint` or `rt build` fails, or after moving code from Node.js to an rt project.
---

1. Let rt make the rewrites that it knows.

   ```sh
   rt fix
   ```

2. List what is left, one diagnostic in each line. The tool `check` of `rt mcp` gives the same.

   ```sh
   rt check --format json
   ```

3. For a code that you do not know, read its page. It has a program with the error and the same one without it.

   ```sh
   rt explain strict::any
   ```

4. Fix the first error of a file and check again. The errors after it often go away with it.

5. End with the warnings and the format.

   ```sh
   rt lint --deny-warnings
   rt fmt
   rt check
   ```

## Conventions

- Correct the cause. A type wider than the value moves the error to another place.
- For `strict::any`, take `unknown` and narrow it, or declare the type of the value.
- For an index that may be `undefined`, check it or use a loop `for…of`.
- A code `habit::…` is a habit of another framework. Its message says what rt has for it.
- Leave `rt-env.d.ts` and the files of `.rt/` as they are. rt writes them again.
