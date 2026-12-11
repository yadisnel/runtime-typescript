# Research: 059 Dependencies

## R1. PubGrub

- Decision: PubGrub (Weizenbaum, 2018) as in Dart's pub and uv.
- Reason: complete and gives human-readable conflict explanations.

## R2. Boundaries in the manifest

- Decision: layer and package rules in `rt.toml`, checked by the compiler (D-053).
- Reason: dependency-cruiser and Nx module boundaries show that architecture rules are kept only when a tool checks them; in rt the module graph is already built by the compiler, so the check costs one pass over it.
