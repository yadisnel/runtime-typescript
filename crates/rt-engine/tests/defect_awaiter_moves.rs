//! A future of the engine wakes the coroutine that waits for it now. Before, it kept the one that polled it first: code that a
//! coroutine left to another in the middle of a wait never went on, and in rt a connection that stayed open stopped reading
//! after a hundred of such requests.
#![cfg(target_os = "linux")]

rt_engine::use_engine_allocator!();

use std::cell::Cell;
use std::future::{Future as StdFuture, poll_fn};
use std::pin::Pin;
use std::rc::Rc;
use std::task::Poll;
use std::time::Duration;

use rt_engine::engine::core::coroutine::make_coroutine;
use rt_engine::engine::core::future::{ExceptionPtr, Future, Promise, make_ready_future};
use rt_engine::engine::core::sleep::sleep_steady as sleep;
use rt_engine::engine::coroutine::as_future::as_future;
use rt_engine::engine::coroutine::generator::experimental::{Generator, Yielder};
use rt_engine::engine::coroutine::parallel_for_each::ParallelForEach;
use rt_engine::engine_test_case;

/// Far more than what waits needs once its promise is kept.
const PATIENCE: Duration = Duration::from_millis(200);

type Waiting = Pin<Box<dyn StdFuture<Output = Result<(), ExceptionPtr>>>>;

/// Makes something that waits for a promise, polls it in a coroutine that goes on without it, leaves it to another one, keeps
/// the promise and expects that the second one ends. `is_over` says whether the first one has ended before that.
fn moves(make: fn(Future<()>) -> Waiting, is_over: bool) -> Future<()> {
    make_coroutine(async move {
        let (mut promise, mut other) = (Promise::<()>::new(), Promise::<()>::new());
        let (mut waiting, goes_on) = (make(promise.get_future()), other.get_future());
        let place = Rc::new(Cell::new(None));
        let to = Rc::clone(&place);
        let first = make_coroutine(async move {
            poll_fn(|context| {
                assert!(waiting.as_mut().poll(context).is_pending());
                Poll::Ready(())
            })
            .await;
            to.set(Some(waiting));
            goes_on.await
        });
        let has_ended = Rc::new(Cell::new(false));
        let (ends, waiting) = (Rc::clone(&has_ended), place.take().expect("what waits"));
        let second = make_coroutine(async move {
            waiting.await?;
            ends.set(true);
            Ok(())
        });
        if is_over {
            other.set_value(());
            first.await?;
            promise.set_value(());
        } else {
            promise.set_value(());
            sleep(PATIENCE).await?;
            other.set_value(());
            first.await?;
        }
        sleep(PATIENCE).await?;
        assert!(has_ended.get(), "nothing woke the coroutine that waits");
        second.await
    })
}

/// What the values of `make` do in both orders.
fn moves_always(make: fn(Future<()>) -> Waiting) -> Future<()> {
    make_coroutine(async move {
        moves(make, true).await?;
        moves(make, false).await
    })
}

engine_test_case!(a_future_moves, { moves_always(|future| Box::pin(async move { future.await })) });

engine_test_case!(a_future_whose_error_is_a_value_moves, {
    moves_always(|future| {
        Box::pin(async move {
            as_future(future).await.ignore_ready_future();
            Ok(())
        })
    })
});

engine_test_case!(several_futures_move, {
    moves_always(|future| {
        Box::pin(async move {
            rt_engine::all!(
                || make_ready_future::<i32>(1),
                || future,
                || make_ready_future::<i32>(2)
            )
            .await?;
            Ok(())
        })
    })
});

engine_test_case!(a_loop_over_futures_moves, {
    moves_always(|future| {
        let mut futures = [Some(future), None];
        Box::pin(ParallelForEach::new(0..2, move |at: usize| {
            futures[at].take().unwrap_or_else(|| make_ready_future(()))
        }))
    })
});

engine_test_case!(the_reader_of_a_generator_moves, {
    moves_always(|future| {
        Box::pin(async move {
            let mut numbers =
                Generator::<i32, Option<i32>>::new(async move |to: &Yielder<i32, Option<i32>>| {
                    future.await?;
                    to.yield_value(7).await;
                    Ok(())
                });
            assert_eq!(numbers.next().await?, Some(7));
            assert_eq!(numbers.next().await?, None);
            Ok(())
        })
    })
});

engine_test_case!(what_moves_can_be_dropped, {
    make_coroutine(async move {
        let mut promise = Promise::<()>::new();
        let mut waiting = Box::pin(promise.get_future().into_future());
        for _ in 0..2 {
            // Each round is another coroutine, and all of them end.
            let place = Rc::new(Cell::new(None));
            let to = Rc::clone(&place);
            make_coroutine(async move {
                poll_fn(|context| {
                    assert!(waiting.as_mut().poll(context).is_pending());
                    Poll::Ready(())
                })
                .await;
                to.set(Some(waiting));
                Ok(())
            })
            .await?;
            waiting = place.take().expect("what waits");
        }
        drop(waiting);
        promise.set_value(());
        sleep(PATIENCE).await
    })
});
