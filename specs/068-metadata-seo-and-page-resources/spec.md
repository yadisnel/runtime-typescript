# Specification 068: Metadata, SEO and page resources

**Branch**: `068-metadata-seo-and-page-resources` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M3 · **Source**: review against modern frameworks (D-039); Next.js 16 Metadata API, `sitemap.ts`, `robots.ts`, `manifest.ts`, icons, `opengraph-image`, `next/script`, `next/font`; HTTP 103 Early Hints; decisions D-043.

## Summary

`Head`, `Title` and `Meta` (042) let a page write its head by hand. Modern frameworks give a typed metadata object
merged from layouts to pages with title templates, canonical and hreflang alternates, Open Graph and Twitter cards;
file conventions for `sitemap.xml`, `robots.txt`, the web manifest and icons; social images generated from JSX;
structured data; third-party scripts with loading strategies; fonts fetched once into the project; and Early Hints so
the browser starts loading critical resources while the server renders. This specification adds all of them, plus an
optional service worker for offline pages.

## User stories

### Story 1: pages search engines understand (P1)

As someone responsible for marketing, I want correct titles, canonical URLs, hreflang, sitemaps and social cards without hand-written tags.

Independent test: the `fullstack` example passes Lighthouse SEO with 100, validates its sitemap against the sitemap XSD, and its Open Graph tags parse with the reference debugger rules.

Acceptance scenarios:

1. Given a layout with `title.template = "%s | Shop"` and a page title `Cart`, then the page title is `Cart | Shop`.

### Story 2: social images from components (P2)

As a developer of a blog, I want each post's share image generated from a JSX template.

Independent test: generate 100 post images at build; each is 1200×630 PNG with the post title shaped correctly in Latin, Arabic and CJK text.

### Story 3: faster first paint (P2)

As a visitor, I want the page resources to start loading before the server finishes.

Independent test: a page whose loader waits 100 ms; the browser starts fetching its CSS and fonts during that wait (103 seen in the trace).

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-metadata.md` exists with its behaviour.
- **FR-002**: Metadata merges from root layout to page: scalar fields are replaced, `title.template` applies to children, `openGraph` and `twitter` objects merge shallowly; the output is valid HTML head markup with escaped values.
- **FR-003**: `generateMetadata` runs in parallel with the loader and its output streams into the head; it never delays the static shell.
- **FR-004**: `sitemap.ts`, `robots.ts` and `manifest.ts` produce their standard formats, cached as static when they read no request data.
- **FR-005**: Social images render with the JSX-to-PNG renderer of D-043, supporting the flexbox subset of the contract (direction, wrap, gap, alignment, padding, borders, border radius, backgrounds and gradients, images, text with embedded fonts and shaping).
- **FR-006**: `jsonLd` escapes `</script>` and HTML-sensitive characters.
- **FR-007**: `Script` applies its strategy, the CSP nonce and Subresource Integrity; `beforeInteractive` is allowed only in the root layout.
- **FR-008**: The server sends 103 Early Hints with the route's critical resources to HTTP/1.1 and HTTP/2 clients.
- **FR-009**: `rt font add` downloads only fonts with an OFL or Apache-2.0 license and stores the license next to them.
- **FR-010**: The optional service worker precaches only hashed assets and the listed pages and never caches responses with `Set-Cookie` or `Cache-Control: private`.

### Success criteria

- **SC-001**: Lighthouse SEO 100 on the `fullstack` pages; sitemaps validate against the official XSD.
- **SC-002**: Social image rendering under 50 ms per 1200×630 image on one core.
- **SC-003**: Every entry has tests.

## Edge cases

- A title longer than 60 characters: `rt lint` warns (`lint::seo-title-length`).
- Two pages with the same canonical URL: `rt check --seo` reports them.
