#[cfg(target_arch = "wasm32")]
fn main() {
    ha_trace::ui::start();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("ha-trace is a browser app: build it with `trunk build --release` and open dist/index.html through a web server.");
}
