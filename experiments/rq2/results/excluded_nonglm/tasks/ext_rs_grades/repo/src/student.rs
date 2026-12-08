#[derive(Debug, Clone, PartialEq)]
pub struct Student {
    pub id: u32,
    pub name: String,
}

impl Student {
    pub fn new(id: u32, name: &str) -> Self {
        Student {
            id,
            name: name.to_string(),
        }
    }
}
