//! The seccomp filter of the worker of `comptime` (015 FR-004), run by a small machine of classic BPF.

use rtc_codegen_harness::confine::filter::{
    ALLOW, ARCHITECTURE, Denied, ENOSYS, EPERM, FAIL, FIRST_ARGUMENT, HAS_BITS, IS_AT_LEAST, IS_EQUAL, Instruction,
    KILL, LOAD, Machine, NUMBER, RETURN, THREAD, TRAP, filter,
};

const PROCESS: u32 = 4321;
const X64: u32 = 0xc000_003e;
const ARM64: u32 = 0xc000_00b7;

/// A system call as the filter sees it.
#[derive(Clone, Copy)]
struct Call {
    architecture: u32,
    number: u32,
    argument: u32,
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
                    FIRST_ARGUMENT => call.argument,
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

/// What the filter of a machine answers to the call `number`.
fn of(machine: Machine, number: u32, argument: u32) -> u32 {
    let architecture = if machine == Machine::X64 { X64 } else { ARM64 };
    answer(&filter(machine, PROCESS), Call { architecture, number, argument })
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
    assert_eq!(answer(&program, Call { architecture: 0x4000_0003, number: 4, argument: 0 }), KILL);
    assert_eq!(answer(&program, Call { architecture: X64, number: 0x4000_0001, argument: 0 }), KILL);
}

#[test]
fn a_denial_goes_in_the_number_of_the_signal() {
    for denied in [Denied::Network, Denied::Process, Denied::Write] {
        assert_eq!(Denied::from_number(denied as i32), Some(denied));
    }
    assert_eq!(Denied::from_number(0), None);
}
