#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let self_test = std::env::args().any(|arg| arg == "--self-test");
    let result = if self_test {
        helper_infrastructure::window::run_self_test()
    } else {
        helper_infrastructure::window::run_app()
    };

    if let Err(err) = result {
        eprintln!("the-helper error: {err}");
        std::process::exit(1);
    }
}
