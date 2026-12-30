#!/usr/bin/env bash
# Builds and tests Ryuzi on Linux (also in WSL). Requires: a Rust toolchain,
# CMake, Ninja or Make, Go, Perl, libssl-dev, binutils (nm/objcopy, for
# btls-sys's prefix-symbols renaming), and libclang for bindgen (btls-sys
# through wreq), e.g. on Debian/Ubuntu: clang libclang-dev cmake ninja-build
# golang libssl-dev binutils.
# A user-local LLVM under ~/local/llvm18 and tools under ~/local/bin are picked
# up when present. The test root must lie outside the home directory, so it
# defaults under /tmp. Arguments are passed to `cargo test`.
set -eu
export PATH="$HOME/local/bin:$HOME/.cargo/bin:$PATH"
if [ -d "$HOME/local/llvm18/usr/lib/llvm-18/lib" ]; then
  export LIBCLANG_PATH="$HOME/local/llvm18/usr/lib/llvm-18/lib"
  export LD_LIBRARY_PATH="$LIBCLANG_PATH:$HOME/local/llvm18/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
  # A relocated libclang still looks for its built-in headers under the install
  # prefix it was built for (/usr/lib/llvm-18), so point bindgen at the
  # user-local resource headers explicitly.
  export BINDGEN_EXTRA_CLANG_ARGS="-I$HOME/local/llvm18/usr/lib/llvm-18/lib/clang/18/include${BINDGEN_EXTRA_CLANG_ARGS:+ $BINDGEN_EXTRA_CLANG_ARGS}"
fi
# btls-sys's BoringSSL archives shadow the system libssl in the linker search
# path; with prefix-symbols they no longer provide the unprefixed symbols the
# openssl crate (native-tls) needs, and --as-needed drops the system library
# before those references are seen. Link the system libraries by absolute
# path, at the end of every link, when they are present.
for lib in libssl.so libcrypto.so; do
  for dir in /usr/lib/x86_64-linux-gnu /usr/lib64 /usr/lib; do
    if [ -e "$dir/$lib" ]; then
      export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=$dir/$lib"
      break
    fi
  done
done
export RYUZI_TEST_ROOT="${RYUZI_TEST_ROOT:-/tmp/ryuzi-test-root}"
export TEMP="${TEMP:-$RYUZI_TEST_ROOT/tmp}"
export TMP="${TMP:-$TEMP}"
mkdir -p "$TEMP"
cd "$(dirname "$0")/../.."
if [ "$#" -gt 0 ]; then
  exec cargo test --locked "$@"
else
  exec cargo test --locked --no-fail-fast
fi
