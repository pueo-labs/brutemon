//! Streaming commands share one stderr writer. Viewers may stop reading
//! or close the pipe while a save or checkpoint is being published.
use pokebrute::{Result, client::Client, world_state::PREFIX};
use std::{
    io::{self, Write},
    sync::{
        OnceLock,
        mpsc::{self, SyncSender},
    },
    thread,
    time::Duration,
};

enum Event {
    Line(String),
    Flush(SyncSender<()>),
}

// The executable serves one command. Its worker subprocesses have separate
// output. This queue is used only for explicit world and starter streams.
static OUTPUT: OnceLock<SyncSender<Event>> = OnceLock::new();

fn start(mut out: impl Write + Send + 'static) -> io::Result<SyncSender<Event>> {
    let (sender, receiver) = mpsc::sync_channel(4);
    thread::Builder::new()
        .name("world-output".into())
        .spawn(move || {
            for event in receiver {
                match event {
                    Event::Line(line) => {
                        if writeln!(out, "{line}").is_err() {
                            break;
                        }
                    }
                    Event::Flush(done) => {
                        let _ = out.flush();
                        let _ = done.send(());
                    }
                }
            }
        })?;
    Ok(sender)
}

pub(crate) fn open() -> Result<()> {
    let output = start(io::stderr())?;
    OUTPUT
        .set(output)
        .map_err(|_| "Observer output already open".into())
}

pub(crate) fn attach(client: &mut Client, enabled: bool) -> Result<()> {
    if enabled {
        OUTPUT.get().ok_or("Missing observer output")?;
        client.watch_world(packet)?;
    }
    Ok(())
}

pub(crate) fn packet(record: &pokebrute::world_state::Packet) -> io::Result<()> {
    let output = OUTPUT.get().ok_or(io::ErrorKind::BrokenPipe)?;
    let line = format!("{PREFIX}{}", serde_json::to_string(record)?);
    // Only the independent feed thread can wait for a queue slot.
    // It retains the published base and coalesces pending samples.
    output
        .send(Event::Line(line))
        .map_err(|_| io::ErrorKind::BrokenPipe.into())
}

pub(crate) fn note(text: std::fmt::Arguments<'_>) {
    if let Some(output) = OUTPUT.get() {
        // Advice also appears in the final report. Never wait for a slow
        // reader from the supervisor or the UI.
        let _ = output.try_send(Event::Line(text.to_string()));
    } else {
        let _ = writeln!(io::stderr().lock(), "{text}");
    }
}

fn drain(output: &SyncSender<Event>) {
    let (done, wait) = mpsc::sync_channel(1);
    if output.try_send(Event::Flush(done)).is_ok() {
        let _ = wait.recv_timeout(Duration::from_millis(250));
    }
}

pub(crate) fn finish() {
    if let Some(output) = OUTPUT.get() {
        drain(output);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Block {
        entered: SyncSender<()>,
        unblock: mpsc::Receiver<()>,
    }
    impl Write for Block {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            self.entered.send(()).unwrap();
            self.unblock.recv().unwrap();
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_stopped_reader_cannot_fill_memory_or_block_final_publication() {
        let (entered, inside) = mpsc::sync_channel(1);
        let (unblock, gate) = mpsc::sync_channel(1);
        let output = start(Block {
            entered,
            unblock: gate,
        })
        .unwrap();
        let line = || Event::Line("view".into());
        assert!(output.try_send(line()).is_ok());
        inside.recv_timeout(Duration::from_secs(5)).unwrap();
        for _ in 0..4 {
            assert!(output.try_send(line()).is_ok());
        }
        assert!(matches!(
            output.try_send(line()),
            Err(mpsc::TrySendError::Full(_))
        ));
        drain(&output);
        unblock.send(()).unwrap();
        assert!(output.send(line()).is_err());
    }
}
