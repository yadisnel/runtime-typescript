# Specification 042: `rt:ui` and server rendering

**Branch**: `042-rt-ui-ssr` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M3 · **Source**: design document sections 8.1 to 8.3, figures 6 and 7, the `rt:ui` row of 12.1, section 13.3.

## Summary

`rt:ui` is rt's UI framework: JSX with signals, with semantics close to Solid. A component runs once, so the compiler
turns it into a sequence of writes on the server and into code that updates specific DOM nodes on the client. On the
server every component compiles to native code that writes HTML bytes into the response in streaming: fixed parts are
precomputed byte strings, every interpolated value is HTML-escaped, and each `Suspense` block is emitted with a marker
and filled when its data arrives, in any order. Route `.tsx` files export a `loader` and a page component; layouts and
error pages wrap their folder. Only components wrapped in `island()` send JavaScript to the browser (043).

## User stories

### Story 1: HTML from the first byte (P1)

As a user of an rt site, I want useful HTML as soon as the request starts, with slow parts filled in as they load.

Independent test: a page with a header and two `Suspense` blocks waiting 100 ms and 300 ms; the shell arrives in under 5 ms, each block at its time, in any order.

Acceptance scenarios:

1. Given the page of section 8.3, when requested, then the first chunk contains the layout and the fallback, and the `Pedidos` HTML follows with a script that places it.

### Story 2: escaping always (P1)

As someone responsible for security, I want every interpolated value escaped, with one explicit way out.

Independent test: an XSS corpus rendered through text, attributes, URLs and `style`.

Acceptance scenarios:

1. Given `<h1>{user.name}</h1>` with `name = "<script>"`, then the output is `&lt;script&gt;`.

### Story 3: pages from route files (P1)

As a developer, I want `src/routes/perfil/[id].tsx` with a `loader` and a page to answer `GET /perfil/:id` with the page.

Independent test: the `fullstack` example's pages answer with the loader's data.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-ui.md` exists with its behaviour.
- **FR-002**: The compiler turns each component into a server render function that writes precomputed byte strings and escaped values into the response buffer (figure 6); no virtual DOM exists.
- **FR-003**: Escaping is context-aware: text content, attribute values, URL attributes (`href`, `src`, `action` with `javascript:` refused) and `style` values; `unsafeHTML` is the only exception.
- **FR-004**: Rendering streams: the shell (head, layout, critical CSS of 045) is flushed at the first `Suspense` or at the end; each `Suspense` emits a fallback with an id and later a `<template>` with its content and an inline script of under 300 bytes that swaps it in; blocks resolve in any order.
- **FR-005**: `Head`, `Title` and `Meta` collect head elements; elements known before the first flush go into the head; later ones are appended by the swap script.
- **FR-006**: `.tsx` route files export `loader` and a default `Page`; `_layout.tsx` and `_error.tsx` wrap their folder (006); the loader's result type types the page's `data`.
- **FR-007**: Control-flow components (`Show`, `For`, `Switch`, `Match`, `Dynamic`) compile to branches and loops on the server.
- **FR-008**: Event handlers and client-only primitives (`effect`, `onMount`, `Portal`) are allowed only in island code; elsewhere `ui::client-only` at compile time.
- **FR-009**: HTML output is well-formed HTML5; void elements, boolean attributes and SVG namespaces follow the HTML standard.
- **FR-010**: A render error inside a `Suspense` block renders the nearest `ErrorBoundary` or `_error.tsx` content in place; before the first flush it becomes the error page with its status.
- **FR-011**: Server rendering of a page allocates in the request arena only (008).

### Success criteria

- **SC-001**: Every symbol has tests; the XSS corpus produces no executable output.
- **SC-002**: A product list page of 100 items renders at least 5 times faster than the same page with React 19 `renderToReadableStream` on Node 24 on the same machine.
- **SC-003**: The shell of the `fullstack` home page arrives in under 5 ms at the 99th percentile under load.

## Edge cases

- A component that reads a signal on the server after an `await`: allowed; the value at that point is rendered.
- A loader that redirects after streaming started: impossible, since loaders finish before the first flush.
