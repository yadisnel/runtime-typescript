//! The memory of the loaded program: the sections of its objects at their places, with their relocations applied.

use std::collections::HashMap;
use std::ptr::NonNull;

use crate::elf::{Object, Relocation, Section};
use crate::relocate::{self, STUB_SIZE};

/// The alignment of a page on every machine that runs the tests, whose pages have 4, 16 or 64 KiB.
const PAGE: usize = 1 << 16;
const READ: i32 = 1;
const WRITE: i32 = 2;
const EXECUTE: i32 = 4;
const PRIVATE: i32 = 2;
const ANONYMOUS: i32 = if cfg!(target_os = "macos") { 0x1000 } else { 0x20 };
/// The `e_machine` of the objects this machine runs.
const MACHINE: u16 = if cfg!(target_arch = "x86_64") { 62 } else { 183 };

unsafe extern "C" {
    fn mmap(address: *mut u8, length: usize, protection: i32, flags: i32, file: i32, offset: i64) -> *mut u8;
    fn mprotect(address: *mut u8, length: usize, protection: i32) -> i32;
    #[cfg(target_arch = "aarch64")]
    fn __clear_cache(start: *mut u8, end: *mut u8);
}

/// Memory of the system that stays for the rest of the process, as the unwinder keeps what it is told about it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Memory {
    start: NonNull<u8>,
    size: usize,
}

impl Memory {
    /// Zeroed memory that can be written.
    fn new(size: usize) -> Self {
        let size = size.next_multiple_of(PAGE);
        // SAFETY: a new private mapping, at an address the system chooses.
        let start = unsafe { mmap(std::ptr::null_mut(), size, READ | WRITE, PRIVATE | ANONYMOUS, -1, 0) };
        assert!(start.addr() != usize::MAX, "there is no memory for the program");
        Self { start: NonNull::new(start).expect("a mapping"), size }
    }

    pub fn address(self, offset: usize) -> u64 {
        self.start.as_ptr().expose_provenance() as u64 + offset as u64
    }

    fn write(self, offset: usize, bytes: &[u8]) {
        assert!(offset + bytes.len() <= self.size, "a write past the program");
        // SAFETY: the range is in the mapping, which nothing else refers to.
        unsafe { self.start.add(offset).copy_from_nonoverlapping(NonNull::from(bytes).cast(), bytes.len()) };
    }

    /// Makes the memory executable and no longer writable.
    fn seal(self) {
        // SAFETY: the whole mapping, whose code is written.
        unsafe {
            #[cfg(target_arch = "aarch64")]
            __clear_cache(self.start.as_ptr(), self.start.add(self.size).as_ptr());
            assert_eq!(mprotect(self.start.as_ptr(), self.size, READ | EXECUTE), 0, "the program cannot be executed");
        }
    }
}

/// The place of a section of a file.
type Places = HashMap<(usize, usize), u64>;

/// The loaded program.
#[derive(Debug)]
pub(crate) struct Image {
    /// The address of each symbol the objects define.
    pub symbols: HashMap<String, u64>,
    /// The addresses of the sections of unwind information, with their sizes.
    pub frames: Vec<(u64, usize)>,
}

/// Gives each section of one kind its offset, and the size of them all.
fn lay_out(objects: &[Object], tls: bool) -> (HashMap<(usize, usize), usize>, usize) {
    let mut offsets = HashMap::new();
    let mut end = 0_usize;
    for (file, object) in objects.iter().enumerate() {
        for section in object.sections.iter().filter(|section| section.tls == tls) {
            end = end.next_multiple_of(section.align);
            offsets.insert((file, section.index), end);
            end += section.data.len();
        }
    }
    (offsets, end)
}

impl Image {
    /// Loads `objects`; `external` gives the address of a symbol none of them defines.
    ///
    /// # Panics
    ///
    /// When a symbol is missing or defined twice, or an object is for another machine.
    pub fn load(files: &[&[u8]], external: &dyn Fn(&str) -> Option<u64>) -> Self {
        let objects: Vec<Object> = files.iter().map(|bytes| Object::read(bytes)).collect();
        assert!(objects.iter().all(|object| object.machine == MACHINE), "an object is for another machine");
        let (code, stubs) = lay_out(&objects, false);
        let (data, size) = lay_out(&objects, true);
        let stubs = stubs.next_multiple_of(STUB_SIZE);
        let names: usize = objects.iter().map(|object| object.symbols.len()).sum();
        let program = Memory::new(stubs + names * STUB_SIZE);
        // The tests run each program in one thread, so its thread-local bindings are plain memory.
        let bindings = Memory::new(size.max(1));
        let places = code.iter().map(|(section, at)| (*section, program.address(*at)));
        let places: Places = places.chain(data.iter().map(|(section, at)| (*section, bindings.address(*at)))).collect();
        let symbols = defined(&objects, &places);
        let mut linker =
            Linker { program, places: &places, symbols: &symbols, external, stubs: HashMap::new(), next: stubs };
        for (file, object) in objects.iter().enumerate() {
            for section in object.sections.iter().filter(|section| !section.tls) {
                let contents = linker.section(file, object, section);
                program.write(code[&(file, section.index)], &contents);
            }
        }
        program.seal();
        Self { frames: frames(&objects, &places), symbols }
    }
}

/// The addresses of the symbols that other files can name.
fn defined(objects: &[Object], places: &Places) -> HashMap<String, u64> {
    let mut out = HashMap::new();
    for (file, object) in objects.iter().enumerate() {
        for symbol in object.symbols.iter().filter(|symbol| symbol.section != 0 && !symbol.local) {
            let Some(place) = places.get(&(file, symbol.section)) else { continue };
            let before = out.insert(symbol.name.clone(), place + symbol.value);
            assert!(before.is_none() || symbol.weak, "two objects define {}", symbol.name);
        }
    }
    out
}

/// The sections of unwind information.
fn frames(objects: &[Object], places: &Places) -> Vec<(u64, usize)> {
    let mut out = Vec::new();
    for (file, object) in objects.iter().enumerate() {
        for section in object.sections.iter().filter(|section| section.name == ".eh_frame") {
            out.push((places[&(file, section.index)], section.data.len()));
        }
    }
    out
}

struct Linker<'a> {
    program: Memory,
    places: &'a Places,
    symbols: &'a HashMap<String, u64>,
    external: &'a dyn Fn(&str) -> Option<u64>,
    /// The jump to each function outside the program, which can be too far for a call.
    stubs: HashMap<String, u64>,
    next: usize,
}

impl Linker<'_> {
    /// The contents of a section with its relocations applied.
    fn section(&mut self, file: usize, object: &Object, section: &Section) -> Vec<u8> {
        let mut data = section.data.clone();
        let place = self.places[&(file, section.index)];
        for relocation in &section.relocations {
            let target = self.target(file, object, relocation);
            relocate::apply(&mut data, place, relocation, target);
        }
        relocate::forget_thread(&mut data, &section.relocations);
        data
    }

    fn target(&mut self, file: usize, object: &Object, relocation: &Relocation) -> u64 {
        let symbol = &object.symbols[relocation.symbol];
        if let Some(place) = self.places.get(&(file, symbol.section)) {
            return place + symbol.value;
        }
        if let Some(address) = self.symbols.get(&symbol.name) {
            return *address;
        }
        if let Some(stub) = self.stubs.get(&symbol.name) {
            return *stub;
        }
        let function = (self.external)(&symbol.name).unwrap_or_else(|| panic!("nothing defines {}", symbol.name));
        self.program.write(self.next, &relocate::stub(function));
        let stub = self.program.address(self.next);
        self.next += STUB_SIZE;
        self.stubs.insert(symbol.name.clone(), stub);
        stub
    }
}
