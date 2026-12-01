slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    AmboWindow::new()?.run()
}
