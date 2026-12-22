//! Two frames as compiled code has them, written by hand: one with a `catch` and one with a `finally`, with the tables
//! `rt_personality` reads.

use std::ptr::NonNull;

use rt_abi::entry::{rt_catch, rt_personality};

/// The start of a function, its tables and the personality routine, in the syntax of each object format.
#[cfg(target_os = "macos")]
macro_rules! head {
    ($name:literal) => {
        concat!(
            ".section __TEXT,__text,regular,pure_instructions\n.globl _",
            $name,
            "\n.p2align 2\n_",
            $name,
            ":\n",
            "L",
            $name,
            "_start:\n.cfi_startproc\n.cfi_personality 155, {personality}\n.cfi_lsda 16, ",
            $name,
            "_tables"
        )
    };
}
#[cfg(target_os = "linux")]
macro_rules! head {
    ($name:literal) => {
        concat!(
            ".pushsection .text.",
            $name,
            ",\"ax\",%progbits\n.globl ",
            $name,
            "\n.p2align 4\n",
            $name,
            ":\n",
            "L",
            $name,
            "_start:\n.cfi_startproc\n.cfi_personality 0x1b, {personality}\n.cfi_lsda 0x1b, ",
            $name,
            "_tables"
        )
    };
}

/// The end of a function and its tables: one call site, whose landing pad has the action `$action`.
#[cfg(target_os = "macos")]
macro_rules! tail {
    ($name:literal, $action:literal) => {
        concat!(".cfi_endproc\n.section __TEXT,__gcc_except_tab\n", tables!($name, $action), "\n.text")
    };
}
#[cfg(target_os = "linux")]
macro_rules! tail {
    ($name:literal, $action:literal) => {
        concat!(
            ".cfi_endproc\n.popsection\n.pushsection .gcc_except_table.",
            $name,
            ",\"a\",%progbits\n",
            tables!($name, $action),
            "\n.popsection"
        )
    };
}
/// The tables. Their symbol is not local to the assembler, because Apple's linker finds the tables of a function by it.
macro_rules! tables {
    ($name:literal, $action:literal) => {
        concat!(
            ".p2align 2
",
            $name,
            "_tables:\n.byte 255, 255, 1\n.uleb128 L",
            $name,
            "_end-L",
            $name,
            "_sites\n",
            "L",
            $name,
            "_sites:\n.uleb128 L",
            $name,
            "_call-L",
            $name,
            "_start\n.uleb128 L",
            $name,
            "_called-L",
            $name,
            "_call\n.uleb128 L",
            $name,
            "_pad-L",
            $name,
            "_start\n.uleb128 ",
            $action,
            "\nL",
            $name,
            "_end:\n.byte 1, 0"
        )
    };
}

#[cfg(target_arch = "aarch64")]
macro_rules! frames {
    () => {
        std::arch::global_asm!(
            head!("rt_test_catch"),
            "stp x29, x30, [sp, #-16]!",
            ".cfi_def_cfa_offset 16\n.cfi_offset w30, -8\n.cfi_offset w29, -16",
            "mov x29, sp",
            ".cfi_def_cfa w29, 16",
            "mov x8, x0\nmov x0, x1",
            "Lrt_test_catch_call:\nblr x8\nLrt_test_catch_called:",
            "mov x0, #0\nldp x29, x30, [sp], #16\nret",
            "Lrt_test_catch_pad:",
            "bl {catch}\nldp x29, x30, [sp], #16\nret",
            tail!("rt_test_catch", 1),
            head!("rt_test_finally"),
            "sub sp, sp, #32\nstp x29, x30, [sp, #16]",
            ".cfi_def_cfa_offset 32\n.cfi_offset w30, -8\n.cfi_offset w29, -16",
            "add x29, sp, #16",
            ".cfi_def_cfa w29, 16",
            "str x2, [sp]\nmov x8, x0\nmov x0, x1",
            "Lrt_test_finally_call:\nblr x8\nLrt_test_finally_called:",
            "ldp x29, x30, [sp, #16]\nadd sp, sp, #32\nret",
            "Lrt_test_finally_pad:",
            "ldr x8, [sp]\nldr x9, [x8]\nadd x9, x9, #1\nstr x9, [x8]\nbl {resume}\nbrk #1",
            tail!("rt_test_finally", 0),
            personality = sym rt_personality,
            catch = sym rt_catch,
            resume = sym _Unwind_Resume,
        );
    };
}
#[cfg(target_arch = "x86_64")]
macro_rules! frames {
    () => {
        std::arch::global_asm!(
            head!("rt_test_catch"),
            "push rbp\n.cfi_def_cfa_offset 16\n.cfi_offset rbp, -16\nmov rbp, rsp\n.cfi_def_cfa_register rbp",
            "mov rax, rdi\nmov rdi, rsi",
            "Lrt_test_catch_call:\ncall rax\nLrt_test_catch_called:",
            "xor eax, eax\npop rbp\nret",
            "Lrt_test_catch_pad:",
            "mov rdi, rax\ncall {catch}\npop rbp\nret",
            tail!("rt_test_catch", 1),
            head!("rt_test_finally"),
            "push rbp\n.cfi_def_cfa_offset 16\n.cfi_offset rbp, -16\nmov rbp, rsp\n.cfi_def_cfa_register rbp",
            "sub rsp, 16\nmov [rbp - 8], rdx\nmov rax, rdi\nmov rdi, rsi",
            "Lrt_test_finally_call:\ncall rax\nLrt_test_finally_called:",
            "leave\nret",
            "Lrt_test_finally_pad:",
            "mov rcx, [rbp - 8]\ninc qword ptr [rcx]\nmov rdi, rax\ncall {resume}\nud2",
            tail!("rt_test_finally", 0),
            personality = sym rt_personality,
            catch = sym rt_catch,
            resume = sym _Unwind_Resume,
        );
    };
}
frames!();

unsafe extern "C-unwind" {
    fn _Unwind_Resume(exception: *mut u8);
    fn rt_test_catch(f: extern "C-unwind" fn(*mut u8), env: *mut u8) -> *mut u8;
    fn rt_test_finally(f: extern "C-unwind" fn(*mut u8), env: *mut u8, count: *mut u64);
}

/// Calls the closure at `env`.
extern "C-unwind" fn call<F: FnMut()>(env: *mut u8) {
    // SAFETY: the callers pass the address of their closure, which outlives the call.
    unsafe { (*env.cast::<std::ffi::c_void>().cast::<F>())() }
}

/// Runs `f` inside the `catch`; the error it threw, if any.
pub fn caught<F: FnMut()>(mut f: F) -> Option<NonNull<u8>> {
    // SAFETY: a function and the closure it takes.
    NonNull::new(unsafe { rt_test_catch(call::<F>, (&raw mut f).cast()) })
}

/// Runs `f` inside the `finally`, which adds 1 to `count` when `f` throws.
pub fn finally<F: FnMut()>(mut f: F, count: &mut u64) {
    // SAFETY: a function, the closure it takes and a counter.
    unsafe { rt_test_finally(call::<F>, (&raw mut f).cast(), count) }
}
