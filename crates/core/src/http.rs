use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("http error: {0}")]
pub struct HttpError(pub String);

pub trait HttpGet: Send + Sync {
    fn get(&self, url: &str) -> Result<String, HttpError>;
}

pub struct UreqHttp {
    agent: ureq::Agent,
}

impl UreqHttp {
    pub fn new(timeout_secs: u64) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(timeout_secs)))
            .build()
            .into();
        Self { agent }
    }
}

impl HttpGet for UreqHttp {
    fn get(&self, url: &str) -> Result<String, HttpError> {
        let mut resp = self
            .agent
            .get(url)
            .call()
            .map_err(|e| HttpError(e.to_string()))?;
        resp.body_mut()
            .read_to_string()
            .map_err(|e| HttpError(e.to_string()))
    }
}
