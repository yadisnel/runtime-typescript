# Contract: IR text format

```text
fn @sum(v0: array<i32>) -> i64 span(src/sum.ts:3:1) {
block0(v0):
    v1 = iconst.i64 0
    v2 = iconst.i64 0
    jump block1(v1, v2)
block1(v3: i64, v4: i64):
    v5 = array_len v0
    v6 = icmp.slt v4, v5
    branch v6, block2, block3
block2:
    preempt_check
    v7 = load_elem v0, v4
    v8 = sext.i64 v7
    v9 = iadd.checked v3, v8 unwind block4
    ...
}
```
