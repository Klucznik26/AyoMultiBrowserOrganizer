use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::time::Duration;
use slint::{ComponentHandle, Timer, Weak};

slint::include_modules!();

// A fresh randomized hash seed supplies cosmetic jitter without a new crate.
fn signature_delay() -> Duration {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(0x414d424f);
    Duration::from_millis(4000 + hasher.finish() % 8001)
}

fn schedule_signature(window: Weak<AmboWindow>) {
    Timer::single_shot(signature_delay(), move || {
        let Some(ui) = window.upgrade() else { return };
        ui.set_signature_pulse(true);
        Timer::single_shot(Duration::from_millis(2100), move || {
            let Some(ui) = window.upgrade() else { return };
            ui.set_signature_pulse(false);
            schedule_signature(window);
        });
    });
}

fn main() -> Result<(), slint::PlatformError> {
    let window = AmboWindow::new()?;
    schedule_signature(window.as_weak());
    window.run()
}
