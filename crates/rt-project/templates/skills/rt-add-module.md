---
name: rt-add-module
description: Add a module with its own boundaries to an rt workspace. Use it when a part of the program has its own data and rules, or when several programs need the same code.
---

A module is a package of the same repository. The rest of the program uses only what its `src/mod.ts` exports.

1. Choose a name in lowercase, with hyphens between its words.

2. Create the module.

   ```sh
   rt module new payments
   ```

   The template `hexagonal` has the layers `domain`, `application` and `infrastructure`. For a library without layers, add
   `--template plain`. A project without `[workspace]` in its `rt.toml` gets one.

3. Replace the example with your own code, from the inside to the outside: the types and the rules in `src/domain/`, what
   the module does in `src/application/`, and what talks to a database or another service in `src/infrastructure/`.

4. Export from `src/mod.ts` only what others call. What their tests need goes in `src/testing.ts`.

5. Add it to the package that uses it. Its name is also the one of the import.

   ```sh
   rt add payments
   ```

6. Check that each layer imports only what it may.

   ```sh
   rt check --boundaries
   ```

7. Run `rt test`.

## Conventions

- `domain` imports no other layer. `application` may import `domain` alone. The rules are in the `rt.toml` of
  the module. When `module::boundary` appears, move the code to the right layer instead of changing the rule.
- `application` declares an interface for what it needs from outside. The class that implements it is in `infrastructure`.
