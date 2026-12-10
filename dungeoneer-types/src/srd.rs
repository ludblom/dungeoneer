use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Choice<T> {
    pub choose: usize,
    pub from: OptionSet<T>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OptionSet<T> {
    pub options: Vec<T>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ReferenceOption {
    pub item: ApiRef,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ApiRef {
    pub index: String,
    pub name: String,
}
