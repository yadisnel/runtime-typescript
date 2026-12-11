# Research: 042 `rt:ui` and server rendering

## R1. Signals instead of a virtual DOM

- Decision: section 8.1.
- Reason: a component that runs once compiles to straight-line writes on the server and targeted updates on the client.
