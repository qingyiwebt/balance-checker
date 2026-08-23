use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct Config {
    pub(crate) listen_addr: String,
    pub(crate) max_hours: i64,
    pub(crate) auth_key: String,
    pub(crate) database: String,
    #[serde(default)]
    pub(crate) upstream: Vec<Upstream>,
}

#[derive(Debug, Deserialize, Clone)]
pub(crate) struct Upstream {
    #[serde(rename = "type")]
    pub(crate) kind: String,
    pub(crate) url: String,
    pub(crate) api_key: String,
    pub(crate) user_id: Option<String>,
    pub(crate) factor: Option<f64>,
}

pub(crate) fn load() -> Result<Config, Box<dyn std::error::Error>> {
    Ok(toml::from_str(&std::fs::read_to_string("config.toml")?)?)
}
