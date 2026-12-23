# Tasks: 023 `rt:collections`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [x] T001 [US1] `std/collections/tests/model/`: property tests of each structure against a reference model; fail first (FR-001, SC-001)
- [x] T002 [US1] `std/collections/tests/hashable.test.ts`: generated `Hashable` for keys, `type::not-hashable` program (FR-003)

## Phase 2: the module
- [x] T003 [US1] `std/collections/`: `Vec`, `Vec.from`, `Vec.withCapacity`, `Vec.prototype.length`, `Vec.prototype.capacity`, `Vec.prototype.get`, `Vec.prototype.at`, `Vec.prototype.set`, `Vec.prototype.push`, `Vec.prototype.pop`, `Vec.prototype.insert`, `Vec.prototype.remove`, `Vec.prototype.swapRemove`, `Vec.prototype.truncate` (FR-001)
- [x] T004 [US1] `std/collections/`: `Vec.prototype.clear`, `Vec.prototype.reserve`, `Vec.prototype.shrinkToFit`, `Vec.prototype.extend`, `Vec.prototype.slice`, `Vec.prototype.sort`, `Vec.prototype.sortUnstable`, `Vec.prototype.binarySearch`, `Vec.prototype.dedup`, `Vec.prototype.retain`, `Vec.prototype.reverse`, `Vec.prototype.contains`, `Vec.prototype.indexOf`, `Vec.prototype.map` (FR-001)
- [x] T005 [US1] `std/collections/`: `Vec.prototype.filter`, `Vec.prototype.forEach`, `Vec.prototype.toArray`, `Vec.prototype.[Symbol.iterator]`, `HashMap`, `HashMap.withCapacity`, `HashMap.prototype.size`, `HashMap.prototype.get`, `HashMap.prototype.getOr`, `HashMap.prototype.has`, `HashMap.prototype.set`, `HashMap.prototype.update`, `HashMap.prototype.getOrInsert`, `HashMap.prototype.delete` (FR-001)
- [x] T006 [US1] `std/collections/`: `HashMap.prototype.clear`, `HashMap.prototype.keys`, `HashMap.prototype.values`, `HashMap.prototype.entries`, `HashMap.prototype.forEach`, `HashMap.prototype.retain`, `HashMap.prototype.reserve`, `HashMap.prototype.toMap`, `HashMap.prototype.[Symbol.iterator]`, `HashSet`, `HashSet.prototype.size`, `HashSet.prototype.add`, `HashSet.prototype.has`, `HashSet.prototype.delete` (FR-001)
- [x] T007 [US1] `std/collections/`: `HashSet.prototype.clear`, `HashSet.prototype.union`, `HashSet.prototype.intersection`, `HashSet.prototype.difference`, `HashSet.prototype.isSubsetOf`, `HashSet.prototype.values`, `HashSet.prototype.retain`, `HashSet.prototype.[Symbol.iterator]`, `Deque`, `Deque.prototype.length`, `Deque.prototype.pushBack`, `Deque.prototype.pushFront`, `Deque.prototype.popBack`, `Deque.prototype.popFront` (FR-001)
- [x] T008 [US1] `std/collections/`: `Deque.prototype.peekBack`, `Deque.prototype.peekFront`, `Deque.prototype.get`, `Deque.prototype.clear`, `Deque.prototype.[Symbol.iterator]`, `BinaryHeap`, `BinaryHeap.prototype.length`, `BinaryHeap.prototype.push`, `BinaryHeap.prototype.pop`, `BinaryHeap.prototype.peek`, `BinaryHeap.prototype.clear`, `BinaryHeap.prototype.intoSortedVec`, `BinaryHeap.prototype.[Symbol.iterator]`, `BTreeMap` (FR-001)
- [x] T009 [US1] `std/collections/`: `BTreeMap.prototype.size`, `BTreeMap.prototype.get`, `BTreeMap.prototype.has`, `BTreeMap.prototype.set`, `BTreeMap.prototype.delete`, `BTreeMap.prototype.first`, `BTreeMap.prototype.last`, `BTreeMap.prototype.range`, `BTreeMap.prototype.floor`, `BTreeMap.prototype.ceiling`, `BTreeMap.prototype.keys`, `BTreeMap.prototype.values`, `BTreeMap.prototype.entries`, `BTreeMap.prototype.clear` (FR-001)
- [x] T010 [US1] `std/collections/`: `BTreeMap.prototype.[Symbol.iterator]`, `BitSet`, `BitSet.prototype.size`, `BitSet.prototype.get`, `BitSet.prototype.set`, `BitSet.prototype.clear`, `BitSet.prototype.flip`, `BitSet.prototype.count`, `BitSet.prototype.and`, `BitSet.prototype.or`, `BitSet.prototype.xor`, `BitSet.prototype.ones`, `BitSet.prototype.[Symbol.iterator]`, `Hashable` (FR-001)
- [x] T011 [US1] `std/collections/`: `Hasher`, `Comparable` (FR-001)
- [x] T012 `crates/rtc-lower/src/hashable.rs`: generated `Hashable` and `Comparable` implementations (FR-003)
- [ ] T013 per-process seed, `--seed` and the flooding test (FR-002, SC-003)
- [x] T014 `crates/rtc-tests/std/collections/specialization.ts`: unboxed specialization check on generated code (FR-004)
- [x] T015 [US2] `BTreeMap` order-16 node tests (FR-005)
- [ ] T016 per-core copies through `submitTo`, JSON and `structuredClone` support (FR-006, FR-007)

## Phase 3: closing
- [ ] T017 benchmark against Node 24 `Map` (SC-002)
- [ ] T018 coverage of `std/collections/` at 95 % (SC-001)
