//!
//! # GigE Vision camera (Arena SDK)
//! - Configuration ([CameraConf])
//! - Device selection by MAC, IP address or index
//! - Frame receiving ([Camera])
//!
mod camera_resolution;
mod camera_conf;
mod camera;

pub use camera_resolution::*;
pub use camera_conf::*;
pub use camera::*;
