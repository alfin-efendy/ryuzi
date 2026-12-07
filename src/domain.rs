//! Pure decisions and the data they work on, free of terminal, network and filesystem I/O: the
//! rules of a Turn, of opening a Workspace, of a Model's identity and of the renderer a launch
//! falls back to after a failed fullscreen start.

pub mod model;
pub mod renderer;
pub mod turn;
pub mod workspace;
