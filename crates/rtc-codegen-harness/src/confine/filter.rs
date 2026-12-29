//! The system calls that the worker of `comptime` cannot make (015 FR-004), as the program of a seccomp filter: classic
//! BPF that reads a `struct seccomp_data`. Making it needs no kernel, so its tests run it on any machine.

/// One instruction, as `struct sock_filter` has it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instruction {
    /// What it does.
    pub code: u16,
    /// How many instructions it skips when its test is true.
    pub if_true: u8,
    /// The same when it is false.
    pub if_false: u8,
    /// Its operand.
    pub operand: u32,
}

/// What a system call asks for that the worker does not have. The number goes with the signal of the kernel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denied {
    /// The network.
    Network = 1,
    /// Another process.
    Process = 2,
    /// A change in the files.
    Write = 3,
}

impl Denied {
    /// The one with a number.
    #[must_use]
    pub fn from_number(number: i32) -> Option<Self> {
        [Self::Network, Self::Process, Self::Write].into_iter().find(|denied| *denied as i32 == number)
    }
}

/// The architecture whose system calls a filter knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Machine {
    /// x86-64.
    X64,
    /// arm64.
    Arm64,
}

/// Puts the word of `struct seccomp_data` at the operand in the register.
pub const LOAD: u16 = 0x20;
/// Whether the register is the operand.
pub const IS_EQUAL: u16 = 0x15;
/// Whether the register is the operand or more.
pub const IS_AT_LEAST: u16 = 0x35;
/// Whether the register has some of the bits of the operand.
pub const HAS_BITS: u16 = 0x45;
/// Ends with the operand as the answer.
pub const RETURN: u16 = 0x06;

/// The place of the number of the call in `struct seccomp_data`.
pub const NUMBER: u32 = 0;
/// The place of its architecture.
pub const ARCHITECTURE: u32 = 4;
/// The place of the low half of its first argument.
pub const FIRST_ARGUMENT: u32 = 16;

/// The kernel makes the call.
pub const ALLOW: u32 = 0x7fff_0000;
/// The kernel ends the process.
pub const KILL: u32 = 0x8000_0000;
/// The kernel sends `SIGSYS`, with the low half of the answer in `si_errno`.
pub const TRAP: u32 = 0x0003_0000;
/// The call fails with the error of the low half of the answer.
pub const FAIL: u32 = 0x0005_0000;

/// The call is not permitted.
pub const EPERM: u32 = 1;
/// There is no such call, so the C library makes the older one.
pub const ENOSYS: u32 = 38;

/// `CLONE_THREAD`: the new task is a thread of this process.
pub const THREAD: u32 = 0x0001_0000;
/// The first number of the calls of the x32 ABI, which are others with the architecture of x86-64.
const X32: u32 = 0x4000_0000;

/// The numbers of the calls of a machine.
struct Calls {
    architecture: u32,
    network: &'static [u32],
    process: &'static [u32],
    write: &'static [u32],
    /// Those that reach around the filter or into other processes.
    privileged: &'static [u32],
    /// Those that send a signal to the process of their first argument.
    signals: &'static [u32],
    clone: u32,
}

/// `clone3`, whose flags are in memory, where no filter can read them.
const CLONE3: u32 = 435;

const X64: Calls = Calls {
    architecture: 0xc000_003e,
    // From `connect` to `getsockopt`; `sendmmsg`, `recvmmsg` and `accept4`.
    network: &[41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 288, 299, 307],
    // `fork`, `vfork`, `execve` and `execveat`.
    process: &[57, 58, 59, 322],
    // `truncate`, the calls of modes, owners, times and attributes, which Landlock does not know.
    write: &[76, 90, 91, 92, 93, 94, 132, 188, 189, 190, 197, 198, 199, 235, 260, 261, 268, 280, 452],
    // `ptrace`, `pivot_root`, `chroot`, mounts, keys, `unshare`, `perf_event_open`, `open_by_handle_at`, `setns`, the
    // memory of other processes, `bpf`, `userfaultfd`, pidfds, `io_uring` and signals through a queue.
    privileged: &[
        101, 129, 155, 161, 165, 166, 248, 249, 250, 272, 297, 298, 304, 308, 310, 311, 321, 323, 424, 425, 426, 427,
        428, 429, 430, 434, 438, 440,
    ],
    // `kill`, `tkill` and `tgkill`.
    signals: &[62, 200, 234],
    clone: 56,
};

const ARM64: Calls = Calls {
    architecture: 0xc000_00b7,
    network: &[198, 199, 200, 201, 202, 203, 204, 205, 206, 207, 208, 209, 210, 211, 212, 242, 243, 269],
    process: &[221, 281],
    write: &[5, 6, 7, 14, 15, 16, 45, 52, 53, 54, 55, 88, 452],
    privileged: &[
        39, 40, 41, 51, 97, 117, 138, 217, 218, 219, 240, 241, 265, 268, 270, 271, 280, 282, 424, 425, 426, 427, 428,
        429, 430, 434, 438, 440,
    ],
    signals: &[129, 130, 131],
    clone: 220,
};

const fn does(code: u16, operand: u32) -> Instruction {
    Instruction { code, if_true: 0, if_false: 0, operand }
}

/// Goes on when the register is `value`, and skips `skipped` instructions when it is not.
const fn only(value: u32, skipped: u8) -> Instruction {
    Instruction { code: IS_EQUAL, if_true: 0, if_false: skipped, operand: value }
}

const fn trap(denied: Denied) -> u32 {
    TRAP | denied as u32
}

/// The filter of the process with the id `process` on `machine`.
#[must_use]
pub fn filter(machine: Machine, process: u32) -> Vec<Instruction> {
    let calls = match machine {
        Machine::X64 => &X64,
        Machine::Arm64 => &ARM64,
    };
    let mut out = vec![
        does(LOAD, ARCHITECTURE),
        Instruction { code: IS_EQUAL, if_true: 1, if_false: 0, operand: calls.architecture },
        does(RETURN, KILL),
        does(LOAD, NUMBER),
        Instruction { code: IS_AT_LEAST, if_true: 0, if_false: 1, operand: X32 },
        does(RETURN, KILL),
    ];
    let groups = [
        (calls.network, trap(Denied::Network)),
        (calls.process, trap(Denied::Process)),
        (calls.write, trap(Denied::Write)),
        (calls.privileged, FAIL | EPERM),
        (&[CLONE3], FAIL | ENOSYS),
    ];
    for (numbers, answer) in groups {
        out.extend(numbers.iter().flat_map(|number| [only(*number, 1), does(RETURN, answer)]));
    }
    let test = |code, operand| Instruction { code, if_true: 1, if_false: 0, operand };
    let mut by_argument = |number: u32, test: Instruction, answer: u32| {
        out.extend([only(number, 4), does(LOAD, FIRST_ARGUMENT), test, does(RETURN, answer), does(RETURN, ALLOW)]);
    };
    by_argument(calls.clone, test(HAS_BITS, THREAD), trap(Denied::Process));
    for signal in calls.signals {
        by_argument(*signal, test(IS_EQUAL, process), FAIL | EPERM);
    }
    out.push(does(RETURN, ALLOW));
    out
}
