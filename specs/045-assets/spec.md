# Specification 045: Assets

**Branch**: `045-assets` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M3 · **Source**: design document chapter 10 (10.1, 10.2), figure 9; decisions D-012, D-029.

## Summary

Images, CSS and fonts are typed modules: importing one gives a typed value, and importing a file that does not exist
is a compile error. At build time images become AVIF and WebP at several widths with their dimensions and an optional
blurred placeholder, CSS modules are scoped per component, critical CSS of each route goes inside the HTML and the
rest into a hashed file, and fonts are cut to the characters the project uses. Every output file is named after the
hash of its content and cached for a year as immutable. Small files go inside the executable already compressed with
gzip and brotli; large ones go to a folder next to it or to a CDN (D-012). All cores read the same memory without
copying; files on disk are sent with `sendfile`. Under `rt dev` assets are served from disk unoptimized.

## User stories

### Story 1: images that do not shift the page (P1)

As a developer, I want `<Image src={logo} sizes="200px" alt="Logo" />` to produce responsive, sized images.

Independent test: the `fullstack` page with images: Lighthouse reports no layout shift from images and modern formats served.

Acceptance scenarios:

1. Given the import of section 10.1, when rendered, then the HTML is the `<img>` of the design document with AVIF sources at 200w and 400w, `width` and `height`.

### Story 2: CSS that loads fast (P1)

As a user, I want the page styled from its first bytes without blocking on a stylesheet.

Independent test: critical CSS inline, the rest loaded with a hashed file; first contentful paint unaffected by the stylesheet.

### Story 3: one file or a folder (P2)

As someone who deploys, I want to choose between embedding everything and serving large files from disk or a CDN.

Independent test: `build.assets.embed` set to `all`, `auto` and `none`; `--cdn <url>` rewrites URLs.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-assets.md` exists with its behaviour.
- **FR-002**: Asset imports are resolved by 006; missing files fail at compile time; only imported or `asset()`-referenced files are included.
- **FR-003**: Images (PNG, JPEG, WebP, AVIF, GIF, SVG) are decoded with `rt-image` (imported `zune-jpeg` and `image-webp`, PNG and GIF written over `rt-deflate`), resized
  with a Lanczos3 filter, encoded to AVIF with `rt-avif` (imported `rav1e` and `ravif`) and to WebP with `rt-image`, at the widths of `Image` usages; SVG is minified and kept as SVG; results are cached by content hash (018).
- **FR-004**: CSS is parsed, scoped (modules), minified and checked by rt's own CSS implementation (D-029); classes used in TypeScript must exist (`asset::css-class`); `url()` references are resolved and hashed.
- **FR-005**: Critical CSS per route is the rules matched by the classes and elements the route's components can render (known at compile time), inlined in the head; the full stylesheet loads with a hashed URL.
- **FR-006**: Fonts are subset with `rt-font` (imported `subsetter`) to the code points of the project's literal strings and `[build.fonts] keep`, packed as WOFF2 with brotli, and preloaded.
- **FR-007**: Output names are `<name>.<hash>.<ext>` with an 8-character BLAKE3 hash; served under `/_a/` with the immutable cache headers of the contract.
- **FR-008**: Files up to `build.assets.inline_max` (default 100 KiB) are embedded in `.rt_assets` with gzip and brotli variants; larger ones go to `dist/<app>.assets/`; `embed = "all" | "none"` changes that (D-012).
- **FR-009**: Embedded assets are read-only memory shared by every core; disk assets are sent with `sendfile` (002) and their file handles cached per core.
- **FR-010**: `--cdn <url>` (or `build.assets.cdn`) prefixes asset URLs and writes `dist/<app>.assets/manifest.json` listing the files to upload; uploading is a deployment action outside the build.
- **FR-011**: Asset processing runs on the host's cores in parallel with compilation.
- **FR-012**: Under `rt dev` assets are served from disk without optimization and reload on change (041 FR-008).

### Success criteria

- **SC-001**: Every entry has tests.
- **SC-002**: Lighthouse on the `fullstack` home page scores 100 in performance on a desktop profile with no layout shift from images.
- **SC-003**: A second build with no asset change does not re-encode any image (cache hits).

## Edge cases

- An image smaller than a requested width: not upscaled; the largest available width is used.
- A CSS `@import` of a remote URL: refused with `asset::remote-import`.
