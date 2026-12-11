# Research: 066 Data cache and partial prerendering

## R1. Semantics of Next.js Cache Components

- Decision: the same three-time model (`stale`, `revalidate`, `expire`) and the same split between `revalidateTag` and `updateTag`, checked in the Next.js documentation through Context7.
- Reason: developers moving from Next.js find the same behaviour under typed names.
