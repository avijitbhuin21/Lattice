#[derive(Debug, Clone, PartialEq)]
pub struct Assignment {
    pub id: u32,
    pub name: String,
    pub max_points: f64,
}

impl Assignment {
    pub fn new(id: u32, name: &str, max_points: f64) -> Self {
        Assignment {
            id,
            name: name.to_string(),
            max_points,
        }
    }
}
