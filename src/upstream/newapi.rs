use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct SelfResponse {
    pub(crate) data: User,
}

#[derive(Debug, Deserialize)]
pub(crate) struct User {
    pub(crate) quota: f64,
}
