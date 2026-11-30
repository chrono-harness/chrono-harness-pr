//! The GitHub CLI webhook relay protocol. The relay URL and the gh credential
//! are used only in memory. Neither belongs in a command line or receipt.

#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
/// GitHub must acknowledge activation of the ID returned to this invocation.
pub fn activation_matches(created: u64, observed: Option<u64>, active: bool) -> (accepted: bool)
    ensures accepted == (created > 0 && observed == Some(created) && active),
{
    created > 0 && observed == Some(created) && active
}
}

#[cfg(not(verus_keep_ghost))]
pub(crate) use transport::{Relay, new_secret};

#[cfg(not(verus_keep_ghost))]
mod transport {
    use std::time::Instant;

    use base64::{Engine, engine::general_purpose::STANDARD};
    use futures_util::{SinkExt, StreamExt};
    use ring::{
        hmac,
        rand::{SecureRandom, SystemRandom},
    };
    use serde_json::Value;
    use tokio::{net::TcpStream, runtime::Runtime, time::timeout_at};
    use tokio_tungstenite::{
        MaybeTlsStream, WebSocketStream, connect_async_with_config,
        tungstenite::{
            Message, client::IntoClientRequest, http::HeaderValue, protocol::WebSocketConfig,
        },
    };

    pub(crate) fn new_secret() -> Result<String, String> {
        let mut bytes = [0; 32];
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| "webhook secret unavailable")?;
        Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
    }

    // GitHub signs the original HTTP body, before JSON decoding.
    pub(crate) fn delivery(
        envelope: &Value,
        key: &hmac::Key,
        limit: usize,
    ) -> Result<Value, &'static str> {
        let body = envelope
            .get("body")
            .or_else(|| envelope.get("Body"))
            .and_then(Value::as_str)
            .ok_or("missing relay body")?;
        if body.len() > limit.div_ceil(3) * 4 {
            return Err("webhook body exceeds limit");
        }
        let bytes = STANDARD.decode(body).map_err(|_| "invalid relay body")?;
        if bytes.len() > limit {
            return Err("webhook body exceeds limit");
        }
        let headers = envelope
            .get("header")
            .or_else(|| envelope.get("Header"))
            .and_then(Value::as_object)
            .ok_or("missing relay headers")?;
        let mut signature_headers = headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("X-Hub-Signature-256"));
        let raw = signature_headers
            .next()
            .and_then(|(_, values)| values.as_array())
            .filter(|values| values.len() == 1)
            .and_then(|values| values[0].as_str())
            .and_then(|value| value.strip_prefix("sha256="))
            .ok_or("missing delivery signature")?;
        if signature_headers.next().is_some() || raw.len() != 64 || !raw.is_ascii() {
            return Err("invalid delivery signature");
        }
        let mut tag = [0; 32];
        for (i, byte) in tag.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&raw[2 * i..2 * i + 2], 16)
                .map_err(|_| "invalid delivery signature")?;
        }
        hmac::verify(key, &bytes, &tag).map_err(|_| "invalid delivery signature")?;
        serde_json::from_slice(&bytes).map_err(|_| "invalid webhook JSON")
    }

    pub(crate) struct Relay {
        runtime: Runtime,
        socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
        limit: usize,
        key: hmac::Key,
    }

    impl Relay {
        pub(crate) fn connect(
            url: &str,
            credential: &[u8],
            secret: &str,
            deadline: Instant,
            limit: usize,
        ) -> Result<Self, String> {
            let mut request = url.into_client_request().map_err(|_| "invalid relay URL")?;
            if request.uri().scheme_str() != Some("wss")
                || request.uri().authority().map(|a| a.as_str())
                    != Some("webhook-forwarder.github.com")
            {
                return Err("unexpected GitHub webhook relay origin".into());
            }
            let token = credential.trim_ascii_end();
            if token.is_empty() {
                return Err("GitHub credential unavailable".into());
            }
            let mut header =
                HeaderValue::from_bytes(token).map_err(|_| "invalid GitHub credential")?;
            header.set_sensitive(true);
            request.headers_mut().insert("Authorization", header);
            // The relay wraps a base64 body with GitHub delivery headers.
            let envelope_limit = limit * 4 / 3 + 65_536;
            let config = WebSocketConfig::default()
                .max_message_size(Some(envelope_limit))
                .max_frame_size(Some(envelope_limit));
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|_| "cannot start webhook transport")?;
            let (socket, _) = runtime
                .block_on(async {
                    timeout_at(
                        deadline.into(),
                        connect_async_with_config(request, Some(config), true),
                    )
                    .await
                })
                .map_err(|_| "relay handshake deadline reached")?
                .map_err(|_| "GitHub relay handshake failed")?;
            Ok(Self {
                runtime,
                socket,
                limit,
                key: hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes()),
            })
        }

        pub(crate) fn next(
            &mut self,
            deadline: Instant,
            receipt: &mut Value,
        ) -> Result<Value, String> {
            if Instant::now() >= deadline {
                receipt["notification_deadline_reached"] = Value::Bool(true);
                return Err("completion notification deadline reached".into());
            }
            let read = async {
                loop {
                    let message = self
                        .socket
                        .next()
                        .await
                        .ok_or("relay closed")?
                        .map_err(|_| "relay read failed")?;
                    let bytes = match message {
                        Message::Text(text) => text.as_bytes().to_owned(),
                        Message::Binary(bytes) => bytes.to_vec(),
                        Message::Close(_) => return Err("relay closed"),
                        Message::Ping(_) => {
                            self.socket.flush().await.map_err(|_| "relay pong failed")?;
                            continue;
                        }
                        Message::Pong(_) | Message::Frame(_) => continue,
                    };
                    let envelope: Value =
                        serde_json::from_slice(&bytes).map_err(|_| "invalid relay envelope")?;
                    let event = delivery(&envelope, &self.key, self.limit)?;
                    self.socket
                        .send(Message::text(r#"{"Status":200,"Header":{},"Body":"T0s="}"#))
                        .await
                        .map_err(|_| "relay acknowledgement failed")?;
                    return Ok(event);
                }
            };
            match self
                .runtime
                .block_on(async { timeout_at(deadline.into(), read).await })
            {
                Ok(result) => result.map_err(String::from),
                Err(_) => {
                    receipt["notification_deadline_reached"] = Value::Bool(true);
                    Err("completion notification deadline reached".into())
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/support/subscription.rs"
        ));
    }
}
