#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    ShortRest,
    LongRest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub index: String,
    pub name: String,
    pub source: String,
    pub maximum: Option<u32>,
    pub used: u32,
    pub recovery: Recovery,
    pub detail: Option<String>,
}
