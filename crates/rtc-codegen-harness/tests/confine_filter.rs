//! The seccomp filter of the worker of `comptime`, run by a small machine of classic BPF.

use rtc_codegen_harness::confine::filter::{
    ALLOW, ARCHITECTURE, Denied, ENOSYS, EPERM, FAIL, FIRST_ARGUMENT, HAS_BITS, IS_AT_LEAST, IS_EQUAL, Instruction,
    KILL, LOAD, Machine, NUMBER, RETURN, SECOND_ARGUMENT, THIRD_ARGUMENT, THREAD, TRAP, filter,
};

const PROCESS: u32 = 4321;
const X64: u32 = 0xc000_003e;
const ARM64: u32 = 0xc000_00b7;

/// A system call as the filter sees it.
#[derive(Clone, Copy)]
struct Call {
    architecture: u32,
    number: u32,
    arguments: [u32; 3],
}

/// What `program` answers to `call`.
fn answer(program: &[Instruction], call: Call) -> u32 {
    let (mut register, mut at) = (0, 0);
    loop {
        let Instruction { code, if_true, if_false, operand } = program[at];
        at += 1;
        let holds = match code {
            LOAD => {
                register = match operand {
                    NUMBER => call.number,
                    ARCHITECTURE => call.architecture,
                    FIRST_ARGUMENT => call.arguments[0],
                    SECOND_ARGUMENT => call.arguments[1],
                    THIRD_ARGUMENT => call.arguments[2],
                    place => panic!("nothing is read at {place}"),
                };
                continue;
            }
            RETURN => return operand,
            IS_EQUAL => register == operand,
            IS_AT_LEAST => register >= operand,
            HAS_BITS => register & operand != 0,
            code => panic!("no instruction {code:#x}"),
        };
        at += usize::from(if holds { if_true } else { if_false });
    }
}

/// What the filter of a machine answers to the call `number` with its first arguments.
fn with(machine: Machine, number: u32, arguments: [u32; 3]) -> u32 {
    let architecture = if machine == Machine::X64 { X64 } else { ARM64 };
    answer(&filter(machine, PROCESS), Call { architecture, number, arguments })
}

/// The same with only the first one.
fn of(machine: Machine, number: u32, argument: u32) -> u32 {
    with(machine, number, [argument, 0, 0])
}

fn trap(denied: Denied) -> u32 {
    TRAP | denied as u32
}

#[test]
fn the_network_other_processes_and_changes_of_files_are_denied() {
    // `socket`, `connect`, `sendto`; `execve`; `truncate`, `fchmod`, `utimensat`.
    let cases = [(Machine::X64, [41, 42, 44], 59, [76, 91, 280]), (Machine::Arm64, [198, 203, 206], 221, [45, 52, 88])];
    for (machine, network, process, write) in cases {
        for number in network {
            assert_eq!(of(machine, number, 0), trap(Denied::Network), "{machine:?} {number}");
        }
        assert_eq!(of(machine, process, 0), trap(Denied::Process), "{machine:?}");
        for number in write {
            assert_eq!(of(machine, number, 0), trap(Denied::Write), "{machine:?} {number}");
        }
    }
}

#[test]
fn a_thread_is_made_and_a_process_is_not() {
    for (machine, clone) in [(Machine::X64, 56), (Machine::Arm64, 220)] {
        assert_eq!(of(machine, clone, THREAD | 0x0f00), ALLOW, "{machine:?}");
        assert_eq!(of(machine, clone, 17), trap(Denied::Process), "{machine:?}");
        assert_eq!(of(machine, 435, 0), FAIL | ENOSYS, "{machine:?}: clone3");
    }
}

#[test]
fn a_signal_goes_only_to_this_process() {
    for (machine, signals) in [(Machine::X64, [62, 200, 234]), (Machine::Arm64, [129, 130, 131])] {
        for number in signals {
            assert_eq!(of(machine, number, PROCESS), ALLOW, "{machine:?} {number}");
            assert_eq!(of(machine, number, 1), FAIL | EPERM, "{machine:?} {number}");
        }
    }
}

#[test]
fn what_reaches_around_the_filter_fails() {
    // `ptrace`, `bpf`, `io_uring_setup` and `setns`.
    for (machine, numbers) in [(Machine::X64, [101, 321, 425, 308]), (Machine::Arm64, [117, 280, 425, 268])] {
        for number in numbers {
            assert_eq!(of(machine, number, 0), FAIL | EPERM, "{machine:?} {number}");
        }
    }
}

/// The memory, the messages and the semaphores that processes share by a number are no files, so Landlock does not know
/// them. The rest changes the machine or how another process runs.
#[test]
fn what_other_processes_and_the_machine_have_fails() {
    // `shmget`, `shmat`, `msgget`, `semget`, `mq_open`; `setpriority`, `sched_setaffinity`, `process_mrelease`;
    // `syslog`, `settimeofday`, `init_module`, `mount_setattr`.
    let cases = [
        (Machine::X64, [29, 30, 68, 64, 240, 141, 203, 448, 103, 164, 175, 442]),
        (Machine::Arm64, [194, 196, 186, 190, 180, 140, 122, 448, 116, 170, 105, 442]),
    ];
    for (machine, numbers) in cases {
        for number in numbers {
            assert_eq!(of(machine, number, 0), FAIL | EPERM, "{machine:?} {number}");
        }
    }
}

#[test]
fn the_limits_and_the_signals_of_a_file_are_of_this_process() {
    /// `F_GETFL`, `F_SETOWN`, `F_SETSIG` and `F_SETOWN_EX`.
    const COMMANDS: [(u32, u32); 4] = [(3, ALLOW), (8, FAIL | EPERM), (10, FAIL | EPERM), (15, FAIL | EPERM)];
    for (machine, limits, control) in [(Machine::X64, 302, 72), (Machine::Arm64, 261, 25)] {
        assert_eq!(of(machine, limits, 0), ALLOW, "{machine:?}");
        assert_eq!(of(machine, limits, 1), FAIL | EPERM, "{machine:?}");
        for (command, expected) in COMMANDS {
            assert_eq!(with(machine, control, [0, command, 0]), expected, "{machine:?} {command}");
        }
    }
}

/// Landlock knows it since its third version: before that, a file that can be read can be emptied.
#[test]
fn a_file_is_not_emptied_when_it_is_opened() {
    const EMPTY: u32 = 0x200;
    for (machine, open_at) in [(Machine::X64, 257), (Machine::Arm64, 56)] {
        assert_eq!(with(machine, open_at, [0, 0, EMPTY]), trap(Denied::Write), "{machine:?}");
        assert_eq!(with(machine, open_at, [0, EMPTY, 0]), ALLOW, "{machine:?}");
        assert_eq!(of(machine, 437, 0), FAIL | ENOSYS, "{machine:?}: openat2");
    }
    assert_eq!(with(Machine::X64, 2, [0, EMPTY, 0]), trap(Denied::Write));
    assert_eq!(with(Machine::X64, 2, [0, 0, EMPTY]), ALLOW);
}

#[test]
fn a_call_that_the_filter_does_not_know_yet_is_not_there() {
    for machine in [Machine::X64, Machine::Arm64] {
        assert_eq!(of(machine, 451, 0), ALLOW, "{machine:?}");
        // `setxattrat`, and one that no kernel has.
        for number in [463, 9999] {
            assert_eq!(of(machine, number, 0), FAIL | ENOSYS, "{machine:?} {number}");
        }
    }
}

#[test]
fn memory_reads_and_the_end_of_the_process_are_allowed() {
    // `read`, `mmap`, `munmap`, `openat` and `exit_group`.
    for (machine, numbers) in [(Machine::X64, [0, 9, 11, 257, 231]), (Machine::Arm64, [63, 222, 215, 56, 94])] {
        for number in numbers {
            assert_eq!(of(machine, number, 0), ALLOW, "{machine:?} {number}");
        }
    }
}

#[test]
fn the_calls_of_another_architecture_end_the_process() {
    let program = filter(Machine::X64, PROCESS);
    // The `write` of 32 bits, and the x32 one.
    assert_eq!(answer(&program, Call { architecture: 0x4000_0003, number: 4, arguments: [0; 3] }), KILL);
    assert_eq!(answer(&program, Call { architecture: X64, number: 0x4000_0001, arguments: [0; 3] }), KILL);
}

#[test]
fn a_denial_goes_in_the_number_of_the_signal() {
    for denied in [Denied::Network, Denied::Process, Denied::Write] {
        assert_eq!(Denied::from_number(denied as i32), Some(denied));
    }
    assert_eq!(Denied::from_number(0), None);
}
