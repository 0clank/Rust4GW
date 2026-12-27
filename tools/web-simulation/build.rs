//! Gives the program in the browser as much stack as each run has in `mcp simulate`, where it is a thread of Rust with 2 MB. Usual there
//! is 1 MB.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_FAMILY").is_ok_and(|family| family == "wasm") {
        println!("cargo:rustc-link-arg-bins=-zstack-size=2097152");
    }
}
