# Research: 043 Islands and static pages

## R1. Claiming instead of re-rendering

- Decision: hydration walks the server DOM and binds signals to existing nodes (section 8.4).
- Reason: no double render, no flash, minimal JavaScript.
