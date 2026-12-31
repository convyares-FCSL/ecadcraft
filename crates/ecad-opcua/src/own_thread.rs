//! The thread that the library runs on. Whatever happens there, the caller has an answer in bounded time.

use std::future::Future;
use std::sync::mpsc;
use std::time::Duration;

use ecad_plc_link::plc::Trouble;
use tokio::runtime::{Builder, Runtime};

/// How much longer than its limit a call is waited for: the timer that ends it runs on the thread itself.
const GRACE: Duration = Duration::from_millis(500);

/// A thread with the library on it. Dropping it ends that without waiting.
pub(crate) struct OwnThread(Option<Runtime>);

impl OwnThread {
    pub(crate) fn start() -> Result<OwnThread, Trouble> {
        let made = Builder::new_multi_thread().worker_threads(1).max_blocking_threads(1).thread_name("opc-ua").enable_all().build();
        made.map(|runtime| OwnThread(Some(runtime))).map_err(|why| Trouble::NotUnderstood(why.to_string()))
    }

    /// Does `work` there, and gives up after `limit`. Work that panicked has no answer, which is a lost link.
    pub(crate) fn call<T: Send + 'static>(
        &self, limit: Duration, work: impl Future<Output = Result<T, Trouble>> + Send + 'static,
    ) -> Result<T, Trouble> {
        let Some(runtime) = &self.0 else { return Err(Trouble::GoneAway) };
        let (answer, answered) = mpsc::channel();
        runtime.spawn(async move {
            let done = tokio::time::timeout(limit, work).await.unwrap_or(Err(Trouble::GoneAway));
            // Nobody waits any more where the time is up.
            let _ = answer.send(done);
        });
        answered.recv_timeout(limit.saturating_add(GRACE)).unwrap_or(Err(Trouble::GoneAway))
    }
}

impl Drop for OwnThread {
    fn drop(&mut self) {
        if let Some(runtime) = self.0.take() {
            runtime.shutdown_background();
        }
    }
}

/// Does `work`, which calls the library and takes no time limit, on a thread of its own. `None`: it panicked, or there was no thread.
pub(crate) fn apart<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    std::thread::Builder::new().name("opc-ua-certificate".to_owned()).spawn(work).ok()?.join().ok()
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_panic_there_is_a_lost_link_here_and_the_next_call_works() {
        let thread = OwnThread::start().unwrap();
        let broken: Result<(), Trouble> = thread.call(Duration::from_secs(5), async { panic!("a fault of the library") });
        assert_eq!(broken, Err(Trouble::GoneAway));
        assert_eq!(thread.call(Duration::from_secs(5), async { Ok(7) }), Ok(7));
        assert_eq!(apart(|| -> u8 { panic!("a fault of the library") }), None);
    }

    #[test]
    fn a_call_ends_at_its_limit_even_when_the_thread_is_stuck() {
        let thread = OwnThread::start().unwrap();
        let since = Instant::now();
        let waits: Result<(), Trouble> = thread.call(Duration::from_millis(50), std::future::pending());
        assert_eq!(waits, Err(Trouble::GoneAway));
        let stuck: Result<(), Trouble> = thread.call(Duration::from_millis(50), async {
            std::thread::sleep(Duration::from_secs(3));
            Ok(())
        });
        assert_eq!(stuck, Err(Trouble::GoneAway));
        assert!(since.elapsed() < Duration::from_secs(2), "{:?}", since.elapsed());
    }
}
