use crate::Error;
use serde_json::Value;
use std::time::Duration;
use ureq::{Agent, Body, http::Response};

pub(crate) fn agent(https_only: bool) -> Agent {
    Agent::config_builder()
        .proxy(None)
        .https_only(https_only)
        .http_status_as_error(false)
        .max_redirects(0)
        .max_response_header_size(16_384)
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into()
}

pub(crate) fn decode(mut response: Response<Body>) -> Result<Value, Error> {
    if response.status() != 200 {
        return Err(Error::Unavailable);
    }
    let data = response
        .body_mut()
        .with_config()
        .limit(1 << 20)
        .read_to_vec()
        .map_err(|_| Error::Unavailable)?;
    serde_json::from_slice(&data).map_err(|_| Error::Unavailable)
}

pub(crate) fn request(agent: &Agent, url: &str, body: Option<Value>) -> Result<Value, Error> {
    let response = match body {
        None => agent.get(url).header("Cache-Control", "no-store").call(),
        Some(json) => agent
            .post(url)
            .header("Cache-Control", "no-store")
            .content_type("application/json")
            .send(json.to_string()),
    };
    decode(response.map_err(|_| Error::Unavailable)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_transport_blocks_plaintext_before_sending() {
        assert_eq!(
            request(&agent(true), "http://127.0.0.1:1/", None),
            Err(Error::Unavailable)
        );
    }

    #[test]
    fn rejects_redirects_large_responses_and_invalid_json() {
        for (status, text) in [
            (302, "{}".to_owned()),
            (503, "{}".to_owned()),
            (200, "x".into()),
            (200, format!("{}{{}}", " ".repeat(1 << 20))),
        ] {
            let response = Response::builder()
                .status(status)
                .body(Body::builder().data(text.as_bytes()))
                .unwrap();
            assert_eq!(decode(response), Err(Error::Unavailable));
        }
    }
}
