//! The operations that `std/storage/` asks for, without the engine.

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use rt_abi::calls::{Asked, Buffer, Ended};
use rt_image::{Image, png};
use rt_std_storage::calls::{Operation, now, serve};

fn asked(operation: i64, numbers: &[i64], file: &[u8]) -> Asked {
    Asked { id: 1, operation, numbers: numbers.to_vec(), texts: Vec::new(), bytes: vec![file.to_vec()] }
}

pub fn served(asked: Asked) -> Ended {
    match pin!(serve(asked)).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(ended) => ended,
        Poll::Pending => panic!("nothing waits without the engine"),
    }
}

fn drawing() -> Vec<u8> {
    png::encode(&Image::new(8, 4, vec![200; 8 * 4 * 4]).expect("an image"))
}

#[test]
fn the_program_gets_the_file_and_what_it_is() {
    let found = now(asked(Operation::Probe as i64, &[], &drawing())).expect("an image");
    assert_eq!((found.numbers, found.texts), (vec![8, 4], vec!["png".to_owned()]));
    let made = served(asked(Operation::Transform as i64, &[4, -1, -1, 1, 70], &drawing())).expect("an image");
    let Buffer::Outside(small) = &made.bytes[0] else { panic!("bytes out of the heap") };
    let found = now(asked(Operation::Probe as i64, &[], small)).expect("an image");
    assert_eq!((found.numbers, found.texts), (vec![4, 2], vec!["webp".to_owned()]));
    let nothing = now(asked(Operation::Probe as i64, &[], b"text")).expect("no error");
    assert!(nothing.numbers.is_empty());
}

#[test]
fn an_error_has_its_code() {
    let code = |numbers: &[i64], file: &[u8]| {
        let error = served(asked(Operation::Transform as i64, numbers, file)).expect_err("an error");
        error.texts[1].clone()
    };
    assert_eq!(code(&[-1; 5], b"text"), "ERR_IMAGE_INPUT");
    assert_eq!(code(&[100_000, 100_000, -1, -1, -1], &drawing()), "ERR_IMAGE_TOO_LARGE");
    assert_eq!(code(&[0, -1, -1, -1, -1], &drawing()), "ERR_IMAGE_OPTIONS");
    assert_eq!(code(&[-1, -1, -1, -1, 300], &drawing()), "ERR_IMAGE_OPTIONS");
    let strange = [now(asked(99, &[], b"")), served(asked(99, &[], b""))];
    for ended in strange {
        assert_eq!(ended.expect_err("an error").texts[1], "ERR_STORAGE_CALL");
    }
}
