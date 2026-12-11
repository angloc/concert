# Rust profile

- Format and lint: Cargo fmt in check mode and Clippy with warnings denied. Check native targets and the WebAssembly library.
- Test: Cargo tests, native reference comparisons and Chromium tests of the Wasm worker.
- Coverage: Rust compiler instrumentation and the matching LLVM tools. Require 95% line coverage across the native Rust crates, independently of other languages. Test code in separate test directories is outside the reported production paths. Wasm-specific source paths are exercised through browser tests.
- Toolchain: the Rust toolchain file pins rustc, Cargo and the LLVM tools component. Build from the directory governed by that file. Commit the Cargo lock files and use `--locked`.
- Install: provision rustup before `make install`. Make installs the pinned toolchain and its listed components and targets.
