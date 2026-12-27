use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayInfo {
    pub id: u64, pub width: u32, pub height: u32,
    pub scale_factor: f64, pub is_primary: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Point { pub x: i32, pub y: i32 }
