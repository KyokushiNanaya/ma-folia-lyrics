// Native bounded frame scheduling and the stable grain frame index.

use std::time::{Duration, Instant};

/// One visible window drives display-rate updates, even when a compositor owns several surfaces.
pub fn window_frames(window: Option<iced::window::Id>) -> iced::Subscription<Instant> {
    iced::event::listen_raw(|event, _, id| match event {
        iced::Event::Window(iced::window::Event::RedrawRequested(at)) => Some((id, at)),
        _ => None,
    })
    .with(window)
    .filter_map(|(selected, (id, at))| (selected == Some(id)).then_some(at))
}

/// Wakes an active visual surface at its cap without accumulating missed frames.
pub fn frames_at(fps: u32) -> iced::Subscription<Instant> {
    iced::Subscription::run_with(fps.max(1), |fps| {
        let interval = Duration::from_secs_f64(1.0 / f64::from(*fps));
        let (mut sender, receiver) = iced::futures::channel::mpsc::channel(0);
        let worker = std::thread::Builder::new().name("folia-frames".into()).spawn(move || {
            // Sleeping for one interval overshoots by a fixed cost on Windows, so the loop targets
            // absolute deadlines instead: the average rate stays at the requested cap.
            let mut due = Instant::now() + interval;
            while !sender.is_closed() {
                let now = Instant::now();
                if due > now {
                    std::thread::sleep(due - now);
                }
                match sender.try_send(Instant::now()) {
                    Ok(()) => due += interval,
                    Err(error) if error.is_disconnected() => break,
                    // A busy UI takes no frame; wait for the next deadline instead of bursting.
                    Err(_) => due = Instant::now() + interval,
                }
                let now = Instant::now();
                if now.saturating_duration_since(due) >= interval {
                    due = now + interval;
                }
            }
        });
        if let Err(error) = worker {
            tracing::error!(error = &error as &dyn std::error::Error, "cannot start visual frame timer");
        }
        receiver
    })
}

/// `time_seconds * 48`, wrapped into `0..4096`, so the hash input stays a small integer.
pub fn grain_frame(time_seconds: f32) -> u32 {
    if !time_seconds.is_finite() || time_seconds <= 0.0 {
        return 0;
    }
    (time_seconds * 48.0).rem_euclid(4096.0) as u32
}
