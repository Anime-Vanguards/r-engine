//! Type-erased stable sort for cold paths (reporting, setup, CLI, tests).
//!
//! Rust's `slice::sort_by` / `slice::sort_by_key` monomorphizes the entire driftsort
//! implementation (~4,000 IR lines) for every `(T, comparator)` pair. Cold callers route
//! through [`by`], [`by_key`], and [`ord`], which instantiate driftsort once (for `usize`)
//! and permute the slice in place via a single non-generic byte-swap routine.

#[doc(hidden)]
pub use r_engine_support::sort::order;

pub(crate) use order::{by, by_key};

/// Sorts `slice` stably in ascending order without monomorphizing `slice::sort` per `T`.
#[doc(hidden)]
pub fn ord<T: Ord>(slice: &mut [T]) {
    by(slice, Ord::cmp);
}

/// Type-erased channels sharing one `mpsc::channel<Box<dyn Any + Send>>` monomorphization.
#[doc(hidden)]
pub mod channel {
    use std::{
        any::Any,
        marker::PhantomData,
        sync::mpsc::{self, RecvError, RecvTimeoutError, SendError, TryRecvError},
        time::Duration,
    };

    pub struct Sender<T: Send + 'static> {
        inner: mpsc::Sender<Box<dyn Any + Send>>,
        _marker: PhantomData<fn(T)>,
    }

    pub struct Receiver<T: Send + 'static> {
        inner: mpsc::Receiver<Box<dyn Any + Send>>,
        _marker: PhantomData<T>,
    }

    pub fn channel<T: Send + 'static>() -> (Sender<T>, Receiver<T>) {
        let (tx, rx) = raw_channel();
        (Sender { inner: tx, _marker: PhantomData }, Receiver { inner: rx, _marker: PhantomData })
    }

    #[inline(never)]
    fn raw_channel() -> (mpsc::Sender<Box<dyn Any + Send>>, mpsc::Receiver<Box<dyn Any + Send>>) {
        mpsc::channel()
    }

    #[inline(never)]
    fn raw_send(tx: &mpsc::Sender<Box<dyn Any + Send>>, value: Box<dyn Any + Send>) -> Result<(), Box<dyn Any + Send>> {
        tx.send(value).map_err(|err| err.0)
    }

    #[inline(never)]
    fn raw_recv(rx: &mpsc::Receiver<Box<dyn Any + Send>>) -> Result<Box<dyn Any + Send>, RecvError> {
        rx.recv()
    }

    #[inline(never)]
    fn raw_try_recv(rx: &mpsc::Receiver<Box<dyn Any + Send>>) -> Result<Box<dyn Any + Send>, TryRecvError> {
        rx.try_recv()
    }

    #[inline(never)]
    fn raw_recv_timeout(rx: &mpsc::Receiver<Box<dyn Any + Send>>, timeout: Duration) -> Result<Box<dyn Any + Send>, RecvTimeoutError> {
        rx.recv_timeout(timeout)
    }

    impl<T: Send + 'static> Sender<T> {
        pub fn send(&self, value: T) -> Result<(), SendError<T>> {
            raw_send(&self.inner, Box::new(value)).map_err(|boxed| SendError(*boxed.downcast::<T>().expect("channel type")))
        }
    }

    impl<T: Send + 'static> Receiver<T> {
        #[doc(hidden)]
        pub fn recv(&self) -> Result<T, RecvError> {
            raw_recv(&self.inner).map(|boxed| *boxed.downcast::<T>().expect("channel type"))
        }

        #[doc(hidden)]
        pub fn try_recv(&self) -> Result<T, TryRecvError> {
            raw_try_recv(&self.inner).map(|boxed| *boxed.downcast::<T>().expect("channel type"))
        }

        pub fn recv_timeout(&self, timeout: Duration) -> Result<T, RecvTimeoutError> {
            raw_recv_timeout(&self.inner, timeout).map(|boxed| *boxed.downcast::<T>().expect("channel type"))
        }
    }
}
