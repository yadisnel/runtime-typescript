# Research: 017 Debugging and stack traces

## R1. Own line table

- Decision: D-024.
- Reason: parsing DWARF at run time to print a stack is slow and DWARF is often stripped in production.
