use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::rc::{Rc, Weak as RcWeak};
use std::time::{Duration, Instant};
use slint::{ComponentHandle, Timer, TimerMode, Weak};

slint::include_modules!();

fn signature_delay() -> Duration {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(0x414d424f);
    Duration::from_millis(4000 + hasher.finish() % 8001)
}

fn schedule_signature(window: Weak<AmboWindow>, timer: RcWeak<Timer>, delay: Duration) {
    Timer::single_shot(delay, move || {
        let (Some(ui), Some(frame_timer)) = (window.upgrade(), timer.upgrade()) else { return };
        ui.set_signature_phase(0.0);
        ui.set_signature_pulse(true);
        let started = Instant::now();
        frame_timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
            let (Some(ui), Some(frame_timer)) = (window.upgrade(), timer.upgrade()) else { return };
            let phase = (started.elapsed().as_secs_f32() / 1.85).min(1.14);
            ui.set_signature_phase(phase);
            if phase >= 1.14 {
                frame_timer.stop();
                ui.set_signature_pulse(false);
                ui.set_signature_phase(0.0);
                schedule_signature(window.clone(), timer.clone(), signature_delay());
            }
        });
    });
}

fn main() -> Result<(), slint::PlatformError> {
    let window = AmboWindow::new()?;
    // The timer is owned by main and is stopped throughout idle intervals.
    let frame_timer = Rc::new(Timer::default());
    schedule_signature(window.as_weak(), Rc::downgrade(&frame_timer), Duration::from_millis(900));
    window.run()
}
