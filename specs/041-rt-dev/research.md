# Research: 041 `rt dev`

## R1. Restart with handover rather than reload in process

- Decision: a new process per change with socket handover.
- Reason: the decision box of 6.6: one engine, the same semantics as production; handover hides the restart.
