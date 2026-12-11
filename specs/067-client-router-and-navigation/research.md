# Research: 067 Client router and navigation

## R1. HTML segments, not a JSON tree

- Decision: soft navigation streams server-rendered HTML of the changed segments.
- Reason: rt has no virtual DOM; HTML is what the server already produces, and islands hydrate by claiming it.
