# Specification 067: Client router and navigation

**Branch**: `067-client-router-and-navigation` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M3 · **Source**: review against modern frameworks (D-039); Next.js 16 `Link`, prefetching, file conventions (`loading`, `not-found`, `forbidden`, `unauthorized`, `global-error`, `template`, `default`), parallel and intercepting routes, typed routes; React Router 7 and SvelteKit navigation; design document sections 6.4 and 8.4.

## Summary

rt pages were plain HTML with islands, and navigation was a full page load or `navigate()` swapping the whole body
(043). Modern frameworks keep the shared layout on screen, fetch only the part of the page that changes, prefetch links
before the click, show a loading state at once, restore scroll, animate with view transitions, type their links, and
have conventions for not-found, forbidden and unauthorized states, parallel slots and modal routes. This specification
adds them, keeping rt's rule that only islands ship JavaScript: the router is part of the client runtime and streams
server-rendered HTML for the changed segments.

## User stories

### Story 1: navigation that feels instant (P1)

As a visitor, I want clicking a link to show the new page at once, with the menu and sidebar staying put.

Independent test: navigate between two pages sharing a layout with an island counter at 3; the counter stays 3; the loading fallback shows within one frame; prefetched pages render without a network wait.

Acceptance scenarios:

1. Given a `Link` in the viewport, when it appears, then its target is prefetched; when clicked, then only the page segment is swapped and the layout islands keep their state.

### Story 2: links that cannot break (P1)

As a developer, I want a link to a route that does not exist to fail at build time.

Independent test: a `Link` with a misspelled path fails `rt check` with `route::unknown-href`.

### Story 3: error states by convention (P1)

As a developer, I want `notFound()`, `forbidden()` and `unauthorized()` to render the nearest page for that state with its status.

Independent test: each helper from a loader at several depths.

### Story 4: modals with real URLs (P2)

As a developer of a photo feed, I want a photo to open in a modal on soft navigation and as a full page on reload.

Independent test: an intercepting route test in Chromium and Firefox.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-router.md` exists with its behaviour.
- **FR-002**: The client router is part of `std/ui/client/` and weighs under 4 KiB with brotli beyond the 6 KiB of D-028; pages without islands and without `Link` usage get none of it, and every `Link` is a working `<a>` without JavaScript.
- **FR-003**: Soft navigation requests `?_rt_segments=<changed>` and the server streams only the changed segments' HTML with their `Suspense` holes; shared layouts and their islands stay mounted; title and head update; focus and screen-reader announcements follow WAI-ARIA guidance.
- **FR-004**: Prefetching uses the Speculation Rules API (`prerender` for `"hover"` intent, `prefetch` for viewport) where supported and `fetch` with low priority elsewhere, honouring `Save-Data` and slow connections.
- **FR-005**: Typed hrefs and `href()` are generated from the route tree (006) into `.rt/types/routes.d.ts`; unknown routes and wrong parameters are type errors.
- **FR-006**: The file conventions `_loading`, `_not-found`, `_forbidden`, `_unauthorized`, `_global-error`, `_template` and `_default` work as the contract says at every folder depth, with their statuses.
- **FR-007**: `notFound()`, `forbidden()` and `unauthorized()` throw special errors that the renderer turns into the nearest convention page; in server functions they become 404, 403 and 401. An `HttpError` (033) with status 401, 403 or 404 thrown by a
  loader, a route or `authorize` (047) renders the same pages.
- **FR-008**: Parallel routes render each `@slot` in its layout with `_default` fallbacks; intercepting routes apply to soft navigation only.
- **FR-009**: View transitions wrap soft navigations where the browser supports them and respect `prefers-reduced-motion`.
- **FR-010**: Scroll is restored on back and forward, and set to the top or to the hash on new navigations.

### Success criteria

- **SC-001**: Every entry has headless-browser tests in Chromium and Firefox.
- **SC-002**: A prefetched soft navigation renders in under 50 ms on a local server; island state in shared layouts survives 100 navigations.
- **SC-003**: The router adds under 4 KiB with brotli.

## Edge cases

- A soft navigation whose response is an error page: rendered in place with its status; the URL updates.
- A navigation to another origin: a normal load.
