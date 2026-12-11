# Specification 066: Data cache and partial prerendering

**Branch**: `066-data-cache-and-partial-prerendering` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M3 · **Source**: review against modern frameworks (D-039); Next.js 16 Cache Components (`use cache`, `cacheLife`, `cacheTag`, `revalidateTag`, `updateTag`, partial prerendering, draft mode, static export); design document sections 8.3 and 8.5; decisions D-040.

## Summary

Modern frameworks cache at the level of a function or a component, invalidate by tag after a mutation, and serve a
page as a static shell sent at once with dynamic holes streamed in the same response. rt had whole-page static
rendering with periodic revalidation (043) and per-core LRU caches (037) but no tagged data cache, no read-your-own-writes
after an action, no shell with holes, no preview mode for content editors and no static export. This specification
adds them in rt's model: typed wrappers instead of directives (D-040), entries per core in the heap, invalidation
broadcast to every core and process, cache headers with surrogate keys for CDNs, and `rt build --static`.

## User stories

### Story 1: fast pages that stay correct (P1)

As a developer of a shop, I want the product list cached for hours and refreshed right after an admin edits a product.

Independent test: a cached `getProduct` tagged `product:<id>`; an action that edits the product and calls `updateTag`; the next page shows the change; a request on another core and another process also sees it.

Acceptance scenarios:

1. Given `cached(getProduct, { life: "hours", tags: (id) => [`product:${id}`] })`, when two requests ask for product 7, then the database is queried once per core.
2. Given an action that calls `updateTag("product:7")`, when the user's next request reads the product, then it gets the new value.

### Story 2: the shell at once, the rest as it comes (P1)

As a visitor, I want the page frame instantly and the personal parts as soon as they are ready.

Independent test: a `prerender = "partial"` page with a cached catalogue and a cart that reads the session; time to first byte under 2 ms at p99 on loopback.

### Story 3: previews for editors (P2)

As a content editor, I want to see unpublished changes on the real page.

Independent test: enable draft mode through a signed preview route and see uncached content; other visitors keep the cached page.

### Story 4: a site without a server (P2)

As a developer of a documentation site, I want to export it as static files.

Independent test: `rt build --static` of a docs example served by a plain static server.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-cache.md` exists with its behaviour.
- **FR-002**: Cache entries live in the core's heap (011) under keys made of the function identity and the serialized arguments, with the size limit and LRU eviction of `[cache]`; values are `Serializable` (015).
- **FR-003**: Cache life follows the `stale`, `revalidate` and `expire` semantics of the contract; background refresh runs once per key per core, and concurrent readers of a missing key share one computation.
- **FR-004**: `revalidateTag` and `revalidatePath` broadcast to every core through `rt:core` channels (030), and to every process through Redis or NATS when `[cache] backend` names one; `updateTag` gives read-your-own-writes for the requests that follow the action.
- **FR-005**: Reading request data (`ctx.cookies`, `ctx.headers`, query, session) or calling `connection()` inside a cached function or component is `cache::request-data` at compile time.
- **FR-006**: `prerender = "partial"` renders the static shell at build time through `comptime` (015) and stores it with gzip and brotli variants; per request, the shell bytes are sent first and the `Suspense` holes stream after them in the same response, with the markers of 042.
- **FR-007**: Shells and cached renders are invalidated by the tags of the cached pieces they contain.
- **FR-008**: Responses from shells and cached renders carry `Cache-Control` from their profile and `Surrogate-Key` and `Cache-Tag` headers; `[cache] cdn_purge` is called on tag invalidation.
- **FR-009**: `draftMode` uses a signed `__Host-` cookie; with it, the request bypasses shells and every cache; enabling it requires a route the developer protects (`rt lint` flags an unprotected one).
- **FR-010**: `rt build --static` exports every request-independent route, its islands and its assets; a route that needs the server fails the export naming the reason.
- **FR-011**: Metrics per cache: hits, misses, stale serves, refreshes, evictions, invalidations (053).

### Success criteria

- **SC-001**: Every entry has tests on several cores and on two processes with a NATS backend.
- **SC-002**: A partial-prerender page has a time to first byte under 2 ms at p99 on loopback with its holes waiting 100 ms.
- **SC-003**: After `updateTag` in an action, 100 % of later requests of the same user see the new value (1,000 trials across 16 cores).

## Edge cases

- A cached function that throws: the error is not cached; a stale value is served if present.
- A tag invalidated during a background refresh: the refreshed value is discarded and recomputed.
