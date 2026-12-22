# Data model: 005 Errors and exceptions

## Error object

| Field | Type | Rule |
| --- | --- | --- |
| name | string | Class name unless set |
| message | string | |
| cause | Error or undefined | |
| code | string or undefined | Registry of `contracts/runtime-error-codes.md` |
| frames | array of return addresses | Up to `stackTraceLimit` |
| async_frames | array of continuation ids | Logical awaiting chain |
| stack_cache | string | Takes the place of `frames` on the first read of `stack` |
