//! Direct I/O (`O_DIRECT`), which only Linux has, without the engine.

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use super::*;

const BLOCK: usize = 4096;
const DIRECT: i64 = OpenHow::READ | OpenHow::WRITE | OpenHow::CREATE | OpenHow::DIRECT;

fn run<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(ended) => ended,
        Poll::Pending => panic!("nothing waits without the engine"),
    }
}

fn open(path: &Path, bits: i64) -> Result<Handle, Error> {
    run(Handle::open(path.to_path_buf(), OpenHow::from_bits(bits), None))
}

#[test]
fn whole_blocks_go_and_come_and_the_rest_is_an_error() {
    let path = std::env::temp_dir().join(format!("rt-std-fs-direct-{}", std::process::id()));
    let handle = open(&path, DIRECT).expect("a file system with direct I/O");
    let data: Vec<u8> = (0..3 * BLOCK).map(|at| u8::try_from(at % 251).expect("a byte")).collect();
    assert_eq!(run(handle.write(data.clone(), Some(0))), Ok(data.len()));
    assert_eq!(run(handle.read(BLOCK, Some(4096))).as_deref(), Ok(&data[BLOCK..2 * BLOCK]));
    assert_eq!(run(handle.write(vec![1; 10], Some(0))).expect_err("a part of a block").code(), "EINVAL");
    // The end of the file is a part of a block.
    run(handle.truncate(9000)).expect("cut");
    let again = open(&path, DIRECT).expect("opened");
    assert_eq!(run(again.read_all()).as_deref(), Ok(&data[..9000]));
    std::fs::remove_file(&path).expect("removed");
}

#[test]
fn a_file_system_without_direct_io_gives_its_error() {
    let error = open(Path::new("/proc/self/status"), OpenHow::READ | OpenHow::DIRECT).err().expect("no direct I/O");
    assert_eq!(error.code(), "EINVAL");
}
