//! The in-memory workspace in the recordings lives under D:\p. Give it the
//! same absolute, component-wise shape on Unix, including the width of the root.
macro_rules! fixture_path {
    ($($part:literal),*) => {
        if cfg!(windows) {
            concat!(r"D:\p" $(, "\\", $part)*)
        } else {
            concat!("/d/p" $(, "/", $part)*)
        }
    };
}
