# Research: 014 Prototype, the fetch handler

## R1. The fetch handler shape

- Decision: `export default { fetch }`, the shape of section 6.3.
- Reason: developers know it from Deno, Bun and Cloudflare Workers; it needs only standard types.
