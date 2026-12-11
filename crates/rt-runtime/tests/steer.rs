//! The classic BPF program that steers each connection of a reuseport group to the core whose CPU received it (002
//! FR-011). A small interpreter of the instructions the program uses runs it with a simulated `SKF_AD_CPU`, on any
//! host; `tests/listen.rs` checks the steering on Linux.

use rt_runtime::steer::{BPF_MAXINSNS, SKF_AD_CPU, SKF_AD_OFF, SockFilter, cpu_program};

/// Runs `program` for a packet received on `cpu` and returns the index of the socket it picks.
fn run(program: &[SockFilter], cpu: u32) -> u32 {
    let mut a: u32 = 0;
    let mut pc = 0;
    loop {
        let insn = program[pc];
        pc += 1;
        match insn.code {
            // ld [SKF_AD_OFF + SKF_AD_CPU]
            0x20 => {
                assert_eq!(insn.k, SKF_AD_OFF.wrapping_add(SKF_AD_CPU), "only the CPU is loaded");
                a = cpu;
            }
            // jeq #k, jt, jf
            0x15 => pc += usize::from(if a == insn.k { insn.jt } else { insn.jf }),
            // mod #k
            0x94 => a %= insn.k,
            // ret #k
            0x06 => return insn.k,
            // ret a
            0x16 => return a,
            other => panic!("instruction {other:#x} is not expected"),
        }
    }
}

#[test]
fn every_cpu_of_a_contiguous_mask_reaches_its_core() {
    let program = cpu_program(&[0, 1, 2, 3]);
    for cpu in 0..4 {
        assert_eq!(run(&program, cpu), cpu);
    }
    // A CPU outside the mask still gets a socket of the group.
    assert_eq!(run(&program, 9), 1);
}

#[test]
fn a_mask_with_holes_maps_each_cpu_to_its_core() {
    let cpus = [0, 2, 4, 6, 9];
    let program = cpu_program(&cpus);
    for (core, cpu) in cpus.iter().enumerate() {
        assert_eq!(run(&program, *cpu), u32::try_from(core).expect("a core index"));
    }
    // CPU 4 is the third core's; modulo alone would have sent it to core 4.
    assert_eq!(run(&program, 4), 2);
    assert_eq!(run(&program, 7), 7 % 5);
    assert_eq!(program.len(), 1 + 2 * cpus.len() + 2);
}

#[test]
fn a_group_too_large_for_a_table_falls_back_to_the_modulo() {
    let cpus: Vec<u32> = (0..3000).map(|c| c * 2).collect();
    let program = cpu_program(&cpus);
    assert!(program.len() <= BPF_MAXINSNS);
    assert_eq!(program.len(), 3);
    assert_eq!(run(&program, 4), 4);
    assert_eq!(run(&program, 3001), 1);
}

#[test]
fn an_empty_group_has_no_program() {
    assert!(cpu_program(&[]).is_empty());
}
