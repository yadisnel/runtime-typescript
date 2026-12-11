# Specification 059: Dependencies

**Branch**: `059-dependencies` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M5 · **Source**: design document chapter 11 (11.1, 11.3), figure 10, section 13.3 (no install scripts); decisions D-014; the owner's request of 11-12-2026 to scale applications to several modules following SOLID and clean architecture; design document sections 6.2 and 11.1; decisions D-053.

## Summary

In strict mode npm does not exist. A dependency is an rt package in strict TypeScript (from the registry, a local path
or a git repository) or a Rust crate or C library through FFI (060); both are compiled into the executable. Packages
are published as source, so the compiler can inline, monomorphize and drop dead code across the whole program.
Versions follow semantic versioning; `rt.lock` fixes exact versions and hashes so builds are reproducible; there is one
version of each package per project; packages run no install scripts and generate code only with `comptime`. `rt audit`
checks locked versions against advisories.


A large rt application is a modular monolith: one executable built from several packages, one per business area,
each with a small public API and internal layers (domain, application, infrastructure). Dependency paths (059) already
make that possible, but the boundaries depended on discipline. This specification makes them part of the build:
workspaces with one lock file and one cache for many packages, an `exports` map that hides everything else of a
package, `@internal` exports, layer and package rules checked at compile time, a ban on cycles between packages,
commands that act on one member, all members or the members a change affects, and a template that creates a module in
the hexagonal shape.

## User stories

### Story 1: add a package and build (P1)

As a developer, I want `rt add fechas` to make `import … from "fechas"` work, reproducibly.

Independent test: add a registry package, a path package and a git package; build; delete caches; build offline from the lock and vendored sources.

Acceptance scenarios:

1. Given `rt add fechas@^2.1`, then `rt.toml` has `fechas = "^2.1"` and `rt.lock` has the exact version with its checksum.

### Story 2: one version per package (P1)

As a developer, I want conflicts reported clearly instead of duplicated code.

Independent test: two dependencies requiring incompatible majors of a third.

Acceptance scenarios:

1. Given `a` needs `x ^1` and `b` needs `x ^2`, then resolution fails with `dep::conflict` naming the chains `a → x ^1` and `b → x ^2`.

### Story 3: advisories (P2)

As someone responsible for security, I want to know when a locked version has a known vulnerability.

Independent test: a fixture advisory database with one affected locked package.

### Story 4: a monolith with real boundaries (P1)

As an architect of a large application, I want the build to refuse an import from the domain layer into `rt:sql` or from `catalog` into `orders`, so that the architecture holds as the team grows.

Independent test: a workspace fixture with the four kinds of violation; each fails `rt check` with its diagnostic; the clean fixture passes.

Acceptance scenarios:

1. Given `modules/catalog/src/domain/product.ts` importing `rt:sql`, when checked, then `module::boundary` names the layer `domain`, the import `rt:sql` and the rule of `modules/catalog/rt.toml`.
2. Given `apps/shop` importing `@shop/catalog/src/infrastructure/sql-product-repository.ts`, then `module::not-exported` lists the exports `.` and `./testing`.

### Story 5: one repository, many packages (P1)

As a developer, I want one lock file, one cache and commands for one member or all, so that a workspace of 30 packages builds and tests like one project.

Independent test: a 30-member workspace: a change in one member rebuilds and retests only it and its dependents with `--affected`.

### Story 6: new modules in the agreed shape (P2)

As a developer, I want `rt module new payments` to create a module with the layers and rules the team uses.

Independent test: the template creates a member that passes `rt check --boundaries`, `rt test` and `rt lint`.

## Requirements

### Functional requirements

- **FR-001**: Every command of `contracts/api-dependencies.md` exists with its behaviour.
- **FR-002**: Resolution uses the PubGrub algorithm over registry, path and git sources with semver requirements, choosing the highest compatible versions; conflicts report the incompatible chains (`dep::conflict`).
- **FR-003**: Each package appears once in the graph (one version per project, section 11.3).
- **FR-004**: `rt.lock` records name, version, source, checksum (SHA-256 of the package archive or the git tree) and dependencies; builds verify checksums; `--locked` refuses to change the lock.
- **FR-005**: Packages are source archives that must pass `rt check`; their `rt.toml` declares exports, `comptime` read paths and features; no code runs at install time.
- **FR-006**: Git sources are fetched into the user cache and pinned to a commit in the lock; path sources are not locked by checksum.
- **FR-007**: npm specifiers and names are refused with `dep::npm` and the alternatives of 006.
- **FR-008**: `rt audit` reads the advisory feed of the registry (061) and supports offline use with a downloaded feed.
- **FR-009**: `rt vendor` copies every locked package into `vendor/` so a build with `--offline` needs no network (SC-002).
- **FR-010**: Every entry of `contracts/api-workspaces.md` exists with its behaviour.
- **FR-011**: A workspace has one `rt.lock`, one cache (018) and one resolution (FR-002) for all members; members reference each other with `{ workspace = true }` and share versions from `[workspace.dependencies]`.
- **FR-012**: Imports from outside a package resolve only to its `exports`; anything else is `module::not-exported`; `@internal` exports are visible only inside their package (`module::internal`).
- **FR-013**: `[boundaries]` layers and rules, and `[workspace.boundaries]` rules between packages, are checked on the module graph of 006 after resolution; each violation is `module::boundary` with the rule and its location; checks run in `rt check`, `rt build`, the language server (064) and `rt check --boundaries`.
- **FR-014**: Cycles between workspace packages are `module::package-cycle` unless `allow_cycles = true`; cycles between modules of one package keep the semantics of 006.
- **FR-015**: Boundaries are compile-time only: they add no code and no run-time cost to the executable.
- **FR-016**: `rt tree --modules` prints the package graph and, with `--layers`, the layer graph, in text, Graphviz `dot` or JSON.
- **FR-017**: `rt build`, `rt test`, `rt lint` and `rt fmt` take `-p`, `--workspace` and, for tests, `--affected <git-ref>`, which selects changed members and their dependents from the workspace graph.
- **FR-018**: `rt module new` creates a member from the `hexagonal` or `plain` template with its `exports`, layers and rules, and adds it to the workspace.
- **FR-019**: Packages published to the registry (061) keep their `exports` and `@internal` marks, and the registry's documentation shows only exported symbols (062).

### Success criteria

- **SC-001**: Every command has e2e tests against a local registry (061) and fixtures.
- **SC-002**: A clean build with an existing lock and vendored sources succeeds without network and gives the same executable bytes.
- **SC-003**: Resolution of a 300-package graph under 200 ms.
- **SC-004**: Each diagnostic has a failing fixture and its fixed version; the clean workspace fixture passes.
- **SC-005**: On a 30-member workspace, `rt check --boundaries` runs in under 300 ms and `rt test --affected` after a one-member change runs only the expected members.
- **SC-006**: A module created by `rt module new` passes `rt check --boundaries`, `rt test` and `rt lint` with no finding.

## Edge cases

- A package whose checksum changed in the registry for the same version: build fails with `dep::checksum` (versions are immutable).
- A git branch dependency: locked to the commit; `rt update <name>` moves it.
- A rule that allows a layer that does not exist: `project::manifest` with the known layer names.
- A file that matches two layers: the first layer in declaration order wins, and `rt check --boundaries --explain <file>` shows which.
