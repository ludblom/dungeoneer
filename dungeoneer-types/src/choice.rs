use serde::{Deserialize, Serialize};

use crate::general::ApiRef;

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
