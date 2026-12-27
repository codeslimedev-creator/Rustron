use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OpenDialogOptions {
    pub title: String,
    pub default_path: String,
    pub filters: Vec<(String, Vec<String>)>,
    pub multi_selections: bool,
    pub open_directory: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenDialogResult { pub canceled: bool, pub file_paths: Vec<String> }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MessageBoxType { None, Info, Error, Question, Warning }
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageBoxOptions {
    pub kind: MessageBoxType, pub title: String, pub message: String,
    pub buttons: Vec<String>, pub default_id: usize, pub cancel_id: Option<usize>,
}
