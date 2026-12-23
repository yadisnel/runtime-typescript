//! The heap against a reference model (011 T007, FR-004): random sequences of allocations, stores, changes of the roots,
//! whole collections and slices of incremental ones, with
//! weak cells among the objects. After each step that collects, every object the model reaches is
//! still there with its fields, and after a full collection nothing else is.

#[path = "common/barrier.rs"]
mod barrier;
mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::ptr::NonNull;
use std::time::Duration;

use barrier::store;
use common::{Core, load, put};
use rt_gc::object::{Elements, kind};
use rt_gc::weak::WeakCell;
use rt_gc::{CollectKind, GcParams, Heap, RootHandle, TypeInfo};

/// A node: two pointer fields, one that may hold anything, and its number. Large nodes have the same fields at the end.
const NODE: u32 = 300;
const LARGE_NODE: u32 = 301;
const LARGE_SIZE: u32 = 40_000;
const NODE_FIELDS: [usize; 4] = [8, 16, 24, 32];
const LARGE_FIELDS: [usize; 4] = [8, 20_000, 39_976, 39_992];
/// Where a weak cell holds its key, its value and its notice.
const CELL_KEY: usize = std::mem::offset_of!(WeakCell, key);
const CELL_FIELDS: [usize; 2] = [std::mem::offset_of!(WeakCell, value), std::mem::offset_of!(WeakCell, notice)];
/// The slots of a list, an element buffer of pointers.
const LIST_SLOTS: usize = 600;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Shape {
    Node,
    Large,
    List,
    Cell,
}

struct Object {
    at: NonNull<u8>,
    shape: Shape,
    /// The numbers of the objects it points to, by field.
    links: BTreeMap<usize, u32>,
    /// The number and the address of the key of a weak cell, until a collection empties the cell.
    key: Option<(u32, *mut u8)>,
}

/// xorshift64*: the same sequence on every run.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let wide = u128::from(self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)) * n as u128;
        usize::try_from(wide >> 64).expect("below n")
    }
}

struct Model {
    random: Random,
    objects: BTreeMap<u32, Object>,
    roots: Vec<(u32, RootHandle)>,
    next: u32,
}

impl Shape {
    fn fields(self) -> Vec<usize> {
        match self {
            Self::Node => NODE_FIELDS[..3].to_vec(),
            Self::Large => LARGE_FIELDS[..3].to_vec(),
            Self::List => (0..LIST_SLOTS).map(|i| size_of::<Elements>() + 8 * i).collect(),
            Self::Cell => CELL_FIELDS.to_vec(),
        }
    }

    /// The bytes of its cell.
    fn cell(self) -> usize {
        match self {
            Self::Node => 48,
            Self::Large => 48 << 10,
            Self::List => 5120,
            Self::Cell => 32,
        }
    }
}

impl Object {
    /// Whether `field` is the one of the value of a cell, which lives only while its key does.
    fn is_value(&self, field: usize) -> bool {
        self.shape == Shape::Cell && field == CELL_FIELDS[0]
    }

    /// Whether it is a cell with a key among `live`.
    fn has_key(&self, live: &BTreeSet<u32>) -> bool {
        self.key.is_some_and(|(key, _)| live.contains(&key))
    }

    /// The value of a cell whose key is among `live`.
    fn value(&self, live: &BTreeSet<u32>) -> Option<u32> {
        self.links.get(&CELL_FIELDS[0]).copied().filter(|_| self.shape == Shape::Cell && self.has_key(live))
    }
}

impl Model {
    fn new(seed: u64) -> Self {
        TypeInfo::register(NODE, 40, &[8, 16, 25]);
        TypeInfo::register(LARGE_NODE, LARGE_SIZE, &[8, 20_000, 39_977]);
        Self { random: Random(seed), objects: BTreeMap::new(), roots: Vec::new(), next: 1 }
    }

    /// A new object, held by a root: the program would have it in a variable.
    fn allocate(&mut self) {
        let live = self.reachable();
        let shape = match self.random.below(40) {
            0 => Shape::Large,
            1 => Shape::List,
            2..12 if !live.is_empty() => Shape::Cell,
            _ => Shape::Node,
        };
        let mut key = None;
        let at = match shape {
            Shape::Cell => {
                let id = live[self.random.below(live.len())];
                let object = self.objects[&id].at;
                key = Some((id, object.as_ptr()));
                // SAFETY: an object that the roots reach.
                unsafe { Heap::weak_cell(object, std::ptr::null_mut(), std::ptr::null_mut()) }.expect("room")
            }
            Shape::Node => Heap::alloc(NODE, 40),
            Shape::Large => Heap::alloc(LARGE_NODE, LARGE_SIZE as usize),
            Shape::List => {
                let list = Heap::alloc(kind::ELEMENTS, 16 + 8 * LIST_SLOTS);
                put(list, 8, [kind::POINTER, 8_u32]);
                list
            }
        };
        let id = self.next;
        self.next += 1;
        match shape {
            Shape::Node => put(at, NODE_FIELDS[3], u64::from(id)),
            Shape::Large => put(at, LARGE_FIELDS[3], u64::from(id)),
            Shape::List | Shape::Cell => {}
        }
        self.roots.push((id, Heap::root(at)));
        self.objects.insert(id, Object { at, shape, links: BTreeMap::new(), key });
    }

    /// The numbers of the objects the roots reach.
    fn reachable(&self) -> Vec<u32> {
        let mut stack: Vec<u32> = self.roots.iter().map(|(id, _)| *id).collect();
        let mut seen = BTreeSet::new();
        while !stack.is_empty() {
            while let Some(id) = stack.pop() {
                if seen.insert(id) {
                    let object = &self.objects[&id];
                    let strong = object.links.iter().filter(|(field, _)| !object.is_value(**field));
                    stack.extend(strong.map(|(_, to)| to));
                }
            }
            // The values of the cells whose keys were reached, which may reach more keys.
            stack.extend(seen.iter().filter_map(|id| self.objects[id].value(&seen)).filter(|to| !seen.contains(to)));
        }
        seen.into_iter().collect()
    }

    /// Stores a pointer between two objects the program can reach, or clears a field.
    fn link(&mut self) {
        let live = self.reachable();
        if live.is_empty() {
            return;
        }
        let (from, to) = (live[self.random.below(live.len())], live[self.random.below(live.len())]);
        let target = self.objects[&to].at;
        let clear = self.random.below(5) == 0;
        let object = self.objects.get_mut(&from).expect("reachable");
        if object.shape == Shape::Cell && !object.has_key(&live.into_iter().collect()) {
            return;
        }
        let fields = object.shape.fields();
        let field = fields[self.random.below(fields.len())];
        if clear {
            store(object.at, field, std::ptr::null_mut());
            object.links.remove(&field);
        } else {
            store(object.at, field, target.as_ptr());
            object.links.insert(field, to);
        }
    }

    fn drop_root(&mut self) {
        if !self.roots.is_empty() {
            let at = self.random.below(self.roots.len());
            self.roots.swap_remove(at);
        }
    }

    /// Forgets what the cells that the collections emptied had: only those whose keys the roots do not reach. Gives
    /// whether any of them had a notice.
    fn forget_dead_keys(&mut self) -> bool {
        let live: BTreeSet<u32> = self.reachable().into_iter().collect();
        for id in &live {
            let object = self.objects.get_mut(id).expect("reachable");
            let Some((_, address)) = object.key else { continue };
            let key = load::<*mut u8>(object.at, CELL_KEY);
            if key.is_null() {
                assert!(!object.has_key(&live), "the key of {id} is alive");
                (object.key, object.links) = (None, BTreeMap::new());
            } else {
                assert_eq!(key, address, "the key of {id}");
            }
        }
        // Until now the notices were alive.
        !Heap::take_notices().is_empty()
    }

    /// Checks every reachable object and forgets the others.
    fn check(&mut self) {
        self.forget_dead_keys();
        let live = self.reachable();
        let reached: BTreeSet<u32> = live.iter().copied().collect();
        self.objects.retain(|id, _| live.binary_search(id).is_ok());
        for (id, object) in &self.objects {
            for field in object.shape.fields() {
                if object.is_value(field) && object.key.is_some() && !object.has_key(&reached) {
                    continue;
                }
                let expected = object.links.get(&field).map_or(std::ptr::null_mut(), |to| self.objects[to].at.as_ptr());
                assert_eq!(load::<*mut u8>(object.at, field), expected, "field {field} of {id}");
            }
            match object.shape {
                Shape::Node => assert_eq!(load::<u64>(object.at, NODE_FIELDS[3]), u64::from(*id)),
                Shape::Large => assert_eq!(load::<u64>(object.at, LARGE_FIELDS[3]), u64::from(*id)),
                Shape::List => assert_eq!(load::<u32>(object.at, 8), kind::POINTER),
                Shape::Cell => assert_eq!(load::<*mut u8>(object.at, CELL_KEY).is_null(), object.key.is_none()),
            }
        }
    }

    /// Two full collections, because the first one may end a mark that started before: only the reachable objects are
    /// left.
    fn check_exact(&mut self) {
        Heap::collect(CollectKind::Major);
        Heap::collect(CollectKind::Major);
        // A notice is a root until it is taken, and may be all that keeps the key of another cell.
        while self.forget_dead_keys() {
            Heap::collect(CollectKind::Major);
        }
        self.check();
        let live: BTreeSet<u32> = self.objects.keys().copied().collect();
        assert!(
            self.objects.values().all(|object| object.key.is_none() || object.has_key(&live)),
            "a dead key is left"
        );
        let bytes: usize = self.objects.values().map(|object| object.shape.cell()).sum();
        assert_eq!(Heap::stats().live_bytes, bytes);
        while Heap::idle_work(Duration::from_secs(1)) {}
        assert_eq!(Heap::stats().heap_bytes, bytes, "the sweep freed everything else");
    }

    fn step(&mut self) {
        match self.random.below(100) {
            0..40 => self.allocate(),
            40..70 => self.link(),
            70..95 => self.drop_root(),
            95 => {
                Heap::collect(CollectKind::Minor);
                self.check();
            }
            96 if self.random.below(4) == 0 => self.check_exact(),
            _ => {
                Heap::idle_work(Duration::ZERO);
                self.check();
            }
        }
    }
}

/// The steps of a sequence and the sequences of each kind of heap; Miri runs fewer, enough for major collections.
const STEPS: usize = if cfg!(miri) { 600 } else { 6_000 };
const SEQUENCES: u64 = if cfg!(miri) { 1 } else { 4 };

fn run(seed: u64, params: GcParams) {
    let _core = Core::start(256 << 20, params);
    let mut model = Model::new(seed);
    for _ in 0..STEPS {
        model.step();
    }
    model.check_exact();
    model.roots.clear();
    model.check_exact();
    let stats = Heap::stats();
    assert_eq!((stats.heap_bytes, stats.live_bytes), (0, 0));
    assert!(stats.major_collections > 4, "{stats:?}");
}

/// A heap that checks itself and collects every 100 KB.
fn small() -> GcParams {
    GcParams { min_threshold: 100_000, ..common::verified() }
}

#[test]
fn a_heap_with_generations_keeps_what_the_model_reaches() {
    for seed in 1..=SEQUENCES {
        run(seed, small());
    }
}

#[test]
fn a_heap_without_generations_keeps_what_the_model_reaches() {
    for seed in 11..11 + SEQUENCES {
        run(seed, GcParams { generational: false, ..small() });
    }
}

#[test]
fn a_heap_under_stress_keeps_what_the_model_reaches() {
    run(21, GcParams { stress: true, ..small() });
}
