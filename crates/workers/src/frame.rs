//! One reusable CPU job overlaps host encoding. The worker takes ownership
//! of the existing scratch and returns it before the caller starts drawing.
use std::sync::mpsc::{self, Receiver, SyncSender};

pub struct FrameWorker<T> {
    requests: SyncSender<T>,
    finished: Receiver<T>,
}

impl<T: Send + 'static> FrameWorker<T> {
    pub fn start(work: fn(&mut T)) -> std::io::Result<Self> {
        let (requests, jobs) = mpsc::sync_channel(1);
        let (done, finished) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("Scene visibility".into())
            .spawn(move || {
                while let Ok(mut job) = jobs.recv() {
                    work(&mut job);
                    if done.send(job).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self { requests, finished })
    }

    /// The two calls cannot overlap successive frames. Neither channel
    /// accumulates work and the host closure stays on the calling thread.
    pub fn run<R>(&mut self, job: T, host: impl FnOnce() -> R) -> (T, R) {
        self.requests
            .try_send(job)
            .unwrap_or_else(|_| unreachable!("one outstanding frame"));
        let result = host();
        let job = self
            .finished
            .recv()
            .unwrap_or_else(|_| unreachable!("visibility worker stopped"));
        (job, result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Arc, thread};

    #[test]
    fn host_and_worker_overlap_and_reuse_one_allocation() -> std::io::Result<()> {
        let gate = Arc::new(std::sync::Barrier::new(2));
        let caller = thread::current().id();
        let mut worker = FrameWorker::start(
            |(barrier, buffer): &mut (Arc<std::sync::Barrier>, Vec<u32>)| {
                barrier.wait();
                buffer.push(1);
            },
        )?;
        let mut data = Vec::with_capacity(32);
        let start = data.as_ptr();
        for n in 1..=32 {
            let ((_, updated), id) = worker.run((gate.clone(), data), || {
                gate.wait();
                thread::current().id()
            });
            assert_eq!(id, caller);
            assert_eq!(updated.as_ptr(), start);
            assert_eq!(updated.len(), n);
            data = updated;
        }
        Ok(())
    }
}
