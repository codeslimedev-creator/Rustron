use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MenuItem {
    Action { label: String, accelerator: Option<String>, enabled: bool, checked: bool },
    Separator,
    Submenu { label: String, items: Vec<MenuItem> },
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Menu { pub items: Vec<MenuItem> }
impl Menu {
    pub fn new(items: Vec<MenuItem>) -> Self { Self { items } }
    pub fn separator() -> Self { Self { items: vec![MenuItem::Separator] } }
}
