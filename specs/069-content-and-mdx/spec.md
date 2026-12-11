# Specification 069: Content collections and MDX

**Branch**: `069-content-and-mdx` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M3 · **Source**: review against modern frameworks (D-039); Astro content collections, Nuxt Content, Next.js MDX; design document section 8.5.

## Summary

Documentation sites, blogs and marketing pages are content written in Markdown with a little interactivity. Astro and
Nuxt validate the frontmatter of such files against a schema and render them at build time; Next.js renders MDX pages.
This specification adds Markdown and MDX pages and typed content collections, rendered at build time into read-only
memory with syntax colouring and no client JavaScript unless an island is used.

## User stories

### Story 1: a blog from Markdown files (P1)

As a developer, I want posts in `content/posts/*.md` with typed frontmatter and a list page sorted by date.

Independent test: a blog example with 100 posts; a post with a missing `date` fails the build naming the file.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-content.md` exists with its behaviour.
- **FR-002**: Markdown follows CommonMark 0.31 with the GitHub extensions of the contract, measured by the CommonMark spec tests; MDX follows MDX 3 syntax for imports, exports and JSX inside Markdown.
- **FR-003**: Frontmatter is validated at build time against the collection's type (048); errors name the file and the field.
- **FR-004**: Content renders at build time into `.rt_pages` and read-only data; colouring uses TextMate grammars at build time, imported from a pinned commit of the grammars that VS Code ships
  (MIT) with their license files; their Oniguruma patterns are translated to the syntax of `rt-regex` at import, and a
  grammar with a pattern that does not translate is left out with its reason in `docs/origin.md`.
- **FR-005**: Markdown pages get metadata from frontmatter and appear in the sitemap of 068.

### Success criteria

- **SC-001**: The CommonMark spec tests pass.
- **SC-002**: Building 1,000 Markdown pages under 10 s on 8 host cores.
- **SC-003**: Every entry has tests.

## Edge cases

- Raw HTML inside Markdown: escaped unless `[content] allow_html = true`, which `rt check --security` lists (056).
- An MDX import of a server-only module from an island: `module::server-in-client`.
