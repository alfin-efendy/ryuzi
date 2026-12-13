# Build BoringSSL without assembly (btls-sys through wreq): a fresh CMake 4.x
# configure on Windows rejects CMAKE_MSVC_RUNTIME_LIBRARY for the ASM_NASM
# language when nasm is present, and fails enable_language(ASM_NASM) when it
# is not. Without assembly the same libraries build either way. The runtime
# library is set directly: with a toolchain file present btls-sys skips its
# own define, and a Debug configure would otherwise link the debug CRT
# (MSVCRTD), which conflicts with the release CRT Rust links against.
set(OPENSSL_NO_ASM "1" CACHE BOOL "" FORCE)
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreadedDLL" CACHE STRING "" FORCE)
