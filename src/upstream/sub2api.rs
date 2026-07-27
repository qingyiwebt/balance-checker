use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct UsageResponse {
    pub(crate) balance: f64,
}
