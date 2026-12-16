// Presents one retained native surface frame at a time without blocking the UI thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use winit::window::Window;

pub(crate) struct Presenter {
    sender: SyncSender<Job>,
    busy: Arc<AtomicBool>,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum SubmitError {
    #[error("window presentation is already in flight")]
    Busy(wgpu::SurfaceTexture),
    #[error("window presentation worker stopped")]
    Closed(wgpu::SurfaceTexture),
}

struct Job {
    frame: wgpu::SurfaceTexture,
    _surface: Arc<wgpu::Surface<'static>>,
    _window: Arc<Window>,
    _flight: InFlight,
}

struct InFlight(Arc<AtomicBool>);

impl Drop for InFlight {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl Presenter {
    pub fn new() -> std::io::Result<Self> {
        let (sender, receiver) = sync_channel::<Job>(1);
        let busy = Arc::new(AtomicBool::new(false));
        // Dropping the sender ends the worker after its current retained frame completes.
        let _worker = std::thread::Builder::new().name("folia-present".into()).spawn(move || {
            while let Ok(job) = receiver.recv() {
                job.frame.present();
            }
        })?;
        Ok(Self { sender, busy })
    }

    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::Acquire)
    }

    pub fn submit(
        &self,
        frame: wgpu::SurfaceTexture,
        surface: Arc<wgpu::Surface<'static>>,
        window: Arc<Window>,
    ) -> Result<(), SubmitError> {
        if self.busy.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
            return Err(SubmitError::Busy(frame));
        }
        let job = Job { frame, _surface: surface, _window: window, _flight: InFlight(self.busy.clone()) };
        match self.sender.try_send(job) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(job)) => Err(SubmitError::Busy(job.frame)),
            Err(TrySendError::Disconnected(job)) => Err(SubmitError::Closed(job.frame)),
        }
    }
}
