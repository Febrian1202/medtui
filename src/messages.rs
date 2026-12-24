//! Messages on stderr that can't hold up the thread that sends them.

use std::{
    io::{self, Write},
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    thread,
    time::Duration,
};

/// Messages that may wait while the terminal holds back output.
const CAPACITY: usize = 8;

/// Writes to stderr from a thread of its own.
///
/// A terminal can hold back output for as long as the user likes: after
/// `Ctrl+S`, or in Windows' console while text is selected. Writing blocks
/// until then, so the thread that has to stop FFmpeg must not do it.
#[derive(Debug)]
pub(crate) struct Messages {
    queue: SyncSender<String>,
    /// Disconnected as soon as everything is written.
    written: Receiver<()>,
}

impl Messages {
    pub(crate) fn to_stderr() -> io::Result<Self> {
        Self::to(io::stderr())
    }

    fn to(mut output: impl Write + Send + 'static) -> io::Result<Self> {
        let (queue, messages) = mpsc::sync_channel::<String>(CAPACITY);
        let (is_writing, written) = mpsc::channel::<()>();
        thread::Builder::new()
            .name("medtui-messages".into())
            .spawn(move || {
                let _is_writing = is_writing;
                for message in messages {
                    // Fails once the terminal is closed. Nobody is left to read.
                    let _ = output.write_all(message.as_bytes());
                }
            })?;
        Ok(Self { queue, written })
    }

    /// Writes `message` when the terminal is ready. Never waits: if too many
    /// messages are held back already, this one is dropped.
    pub(crate) fn offer(&self, message: String) {
        let _ = self.queue.try_send(message);
    }

    /// Like [`Self::offer`], but waits instead of dropping the message. Only for
    /// when there is nothing left to stop or to clean up.
    pub(crate) fn send(&self, message: String) {
        // Only fails if the thread panicked, which was already reported.
        let _ = self.queue.send(message);
    }

    /// Waits until every message is written.
    pub(crate) fn finish(self) {
        let Self { queue, written } = self;
        drop(queue);
        // Nothing is ever sent, so this returns when the thread ends.
        let _ = written.recv();
    }

    /// Like [`Self::finish`], but gives up after `limit`. Returns whether every
    /// message was written.
    pub(crate) fn finish_within(self, limit: Duration) -> bool {
        let Self { queue, written } = self;
        drop(queue);
        written.recv_timeout(limit) != Err(RecvTimeoutError::Timeout)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// Holds back output while the lock is taken.
    #[derive(Clone, Default)]
    struct Terminal(Arc<Mutex<Vec<u8>>>);

    impl Write for Terminal {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().expect("no panic").write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn finishing_waits_for_every_message_in_order() {
        let terminal = Terminal::default();
        let messages = Messages::to(terminal.clone()).expect("thread starts");
        for index in 0..100 {
            messages.send(format!("{index},"));
        }
        messages.finish();

        let expected: String = (0..100).map(|index| format!("{index},")).collect();
        let written = terminal.0.lock().expect("no panic");
        assert_eq!(String::from_utf8_lossy(&written), expected);
    }

    #[test]
    fn a_blocked_terminal_delays_neither_offers_nor_a_limited_finish() {
        let terminal = Terminal::default();
        let messages = Messages::to(terminal.clone()).expect("thread starts");
        let blocked = terminal.0.lock().expect("no panic");

        // Would never return if an offer waited, because nothing is written.
        for _ in 0..CAPACITY * 2 {
            messages.offer("x".into());
        }
        assert!(!messages.finish_within(Duration::from_millis(20)));
        drop(blocked);
    }
}
