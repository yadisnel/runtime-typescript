# Contract: `.rt_lines`

| Part | Content |
| --- | --- |
| Header | magic `RTLN`, version u16, counts |
| File table | file path strings |
| Function table | name string, file index |
| Range table | sorted `(start offset from text base, function index)` delta-encoded with LEB128 |
| Line table | per range, `(offset delta, line delta, column)` LEB128 |
