//! Why a check failed, as far as Voyager knows. A guess would send somebody looking in the wrong place.
use voyager_core::Chain;
use voyager_live::Value;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    /// The browser says that it has no connection.
    Offline,
    /// The service refused, because it was asked too often.
    Busy,
    /// No answer in the time a request gets.
    Slow,
    /// NEAR has no account with this name.
    NoAccount,
    /// Every other error, and an answer that didn't pass the checks.
    Unknown,
}

impl Reason {
    pub fn status(code: u16) -> Self {
        if code == 429 {
            Self::Busy
        } else {
            Self::Unknown
        }
    }

    /// What an answer means if no balance comes out of it.
    pub fn answer(chain: Chain, answer: &Value) -> Self {
        if chain == Chain::Near && answer["error"]["cause"]["name"] == "UNKNOWN_ACCOUNT" {
            Self::NoAccount
        } else {
            Self::Unknown
        }
    }

    /// Follows "We couldn't check this account."
    pub fn text(self, chain: Chain) -> String {
        let provider = chain.provider();
        match self {
            Self::Offline => " This device is offline.".into(),
            Self::Busy => format!(" {provider} gets too many requests right now."),
            Self::Slow => format!(" {provider} didn’t answer in time."),
            Self::NoAccount => format!(" {} has no account with this name.", chain.name()),
            Self::Unknown => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_known_reason_is_named() {
        for code in [0, 203, 404, 500, 503] {
            assert_eq!(Reason::status(code), Reason::Unknown);
        }
        let near = Chain::Near;
        assert_eq!(
            Reason::status(429).text(near),
            " rpc.mainnet.fastnear.com gets too many requests right now."
        );
        // The way NEAR answers about a name nobody has.
        let missing = r#"{"jsonrpc":"2.0","id":1,"error":{"name":"HANDLER_ERROR","code":-32000,"message":"Server error","cause":{"name":"UNKNOWN_ACCOUNT","info":{"requested_account_id":"sample.near"}}}}"#;
        let missing: Value = serde_json::from_str(missing).unwrap();
        let reason = Reason::answer(near, &missing);
        assert_eq!(reason.text(near), " NEAR has no account with this name.");
        for (chain, answer) in [
            (Chain::Bitcoin, missing),
            (
                near,
                serde_json::json!({"error": {"cause": {"name": "UNKNOWN_BLOCK"}}}),
            ),
            (near, serde_json::json!({"error": "UNKNOWN_ACCOUNT"})),
            (near, Value::Null),
        ] {
            assert_eq!(Reason::answer(chain, &answer), Reason::Unknown);
        }
        assert_eq!(Reason::Unknown.text(near), "");
    }
}
