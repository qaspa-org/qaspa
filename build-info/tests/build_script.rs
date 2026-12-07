#![allow(dead_code)]

// Build-script edge cases are part of the package contract. Include the exact
// build script in a test target so its #[cfg(test)] fixtures execute under
// cargo nextest/cargo test rather than remaining uncompiled build-script code.
mod build_script {
    include!("../build.rs");
}
