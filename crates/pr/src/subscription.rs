//! Subscribe to GitHub's CLI webhook service, using the hook returned by
//! this invocation. The authenticated WebSocket only wakes a fresh API read.
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
pub fn created_subscription(name: &str, actual: &str, expected: &str, id: u64) -> (owned: bool)
    ensures owned == (name@ == "cli"@ && actual@ == expected@ && id > 0),
{
    id > 0 && same_text(name, "cli") && same_text(actual, expected)
}
}
#[cfg(verus_keep_ghost)]
use super::same_text;
#[cfg(not(verus_keep_ghost))]
use crate::verified_snapshot::same_text;

#[cfg(not(verus_keep_ghost))]
pub(crate) use native::with_subscription;

#[cfg(not(verus_keep_ghost))]
mod native {
    use crate::{Client, gh_process, snapshot};
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde_json::{Value, json};
    use std::{
        fs::File,
        io::{self, Read},
        net::{TcpStream, ToSocketAddrs},
        path::Path,
        time::{Duration, Instant},
    };
    use tungstenite::{
        Error, Message, WebSocket, client::IntoClientRequest, protocol::WebSocketConfig,
        stream::MaybeTlsStream,
    };

    const SERVICE: &str = "webhook-forwarder.github.com";
    type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

    struct Owner<'a> {
        client: &'a Client,
        path: String,
        id: u64,
    }

    fn private_call(
        client: &Client,
        args: &[String],
        input: &[u8],
        timeout: Duration,
    ) -> Result<Vec<u8>, String> {
        if timeout.is_zero() {
            return Err("subscription operation deadline reached".into());
        }
        let data = gh_process::run(
            &client.root,
            Path::new(&client.executable),
            args,
            &client.env,
            input,
            timeout,
            client.config.output_limit_bytes,
        )
        .map_err(|_| "subscription GitHub process failed")?;
        if data.failure.is_some() || data.exit_code != Some(0) || data.signal.is_some() {
            let operation = if args.first().is_some_and(|a| a == "auth") {
                "auth"
            } else {
                args.get(2).map(String::as_str).unwrap_or("api")
            };
            let status = serde_json::from_slice::<Value>(&data.stdout)
                .ok()
                .and_then(|r| r["status"].as_str()?.parse::<u16>().ok());
            return Err(format!(
                "subscription {operation} unavailable (HTTP {status:?})"
            ));
        }
        Ok(data.stdout)
    }

    impl Owner<'_> {
        fn cleanup(&self) -> Result<(), String> {
            let path = format!("{}/{}", self.path, self.id);
            private_call(
                self.client,
                &["api".into(), "-X".into(), "DELETE".into(), path],
                &[],
                Duration::from_secs(self.client.config.api_timeout_seconds),
            )
            .map(|_| ())
        }
    }

    fn remaining(end: Instant) -> Result<Duration, String> {
        let duration = end.saturating_duration_since(Instant::now());
        if duration.is_zero() {
            Err("subscription deadline reached".into())
        } else {
            Ok(duration)
        }
    }

    fn socket(url: &str, token: &str, end: Instant, limit: usize) -> Result<Socket, String> {
        let mut request = url
            .into_client_request()
            .map_err(|_| "invalid GitHub subscription URL")?;
        let uri = request.uri();
        if uri.scheme_str() != Some("wss")
            || uri.authority().map(|s| s.as_str()) != Some(SERVICE)
            || !(uri.path() == "/forward" || uri.path().starts_with("/forward/"))
        {
            return Err("unexpected GitHub notification service".into());
        }
        let value = token
            .parse()
            .map_err(|_| "invalid GitHub notification credential")?;
        request.headers_mut().insert("Authorization", value);
        let mut stream = None;
        for address in (SERVICE, 443)
            .to_socket_addrs()
            .map_err(|_| "notification service DNS failed")?
        {
            if let Ok(connection) = TcpStream::connect_timeout(&address, remaining(end)?) {
                stream = Some(connection);
                break;
            }
        }
        let tcp = stream.ok_or("notification service connection failed")?;
        let handshake_budget = remaining(end)?;
        tcp.set_read_timeout(Some(handshake_budget))
            .and_then(|_| tcp.set_write_timeout(Some(handshake_budget)))
            .map_err(|_| "cannot bound notification handshake")?;
        let size = limit.saturating_mul(2).saturating_add(65536);
        let config = WebSocketConfig::default()
            .max_message_size(Some(size))
            .max_frame_size(Some(size));
        tungstenite::client_tls_with_config(request, tcp, Some(config), None)
            .map(|(ws, _)| ws)
            .map_err(|_| "notification TLS handshake failed".into())
    }

    pub(crate) struct Stream {
        socket: Socket,
        end: Instant,
        limit: usize,
    }

    impl Stream {
        pub(crate) fn next(&mut self, receipt: &mut Value) -> Result<Value, String> {
            loop {
                let time = self.end.saturating_duration_since(Instant::now());
                if time.is_zero() {
                    receipt["notification_deadline_reached"] = json!(true);
                    return Err("completion notification deadline reached".into());
                }
                let tcp = match self.socket.get_mut() {
                    MaybeTlsStream::NativeTls(stream) => stream.get_mut(),
                    _ => return Err("expected TLS notification connection".into()),
                };
                tcp.set_read_timeout(Some(time))
                    .and_then(|_| tcp.set_write_timeout(Some(time)))
                    .map_err(|_| "cannot bound notification read")?;
                let message = match self.socket.read() {
                    Ok(Message::Text(text)) => text,
                    Ok(Message::Ping(_) | Message::Pong(_)) => continue,
                    Err(Error::Io(e))
                        if matches!(
                            e.kind(),
                            io::ErrorKind::Interrupted
                                | io::ErrorKind::TimedOut
                                | io::ErrorKind::WouldBlock
                        ) =>
                    {
                        continue;
                    }
                    _ => return Err("GitHub notification stream closed".into()),
                };
                let frame = snapshot::response(message.as_bytes())?;
                let body = frame["Body"]
                    .as_str()
                    .or_else(|| frame["body"].as_str())
                    .ok_or("missing GitHub webhook body")?;
                let data = STANDARD
                    .decode(body)
                    .map_err(|_| "invalid GitHub webhook body")?;
                if data.len() > self.limit {
                    return Err("notification exceeds configured byte limit".into());
                }
                let payload = snapshot::response(&data)?;
                self.socket
                    .send(Message::Text(
                        r#"{"Status":200,"Header":{},"Body":"T0s="}"#.into(),
                    ))
                    .map_err(|_| "cannot acknowledge GitHub notification")?;
                return Ok(payload);
            }
        }
    }

    pub(crate) fn with_subscription<T>(
        client: &mut Client,
        read: impl FnOnce(&mut Client, &mut Stream) -> Result<T, String>,
    ) -> Result<T, String> {
        let end = client.started + client.budget;
        let bound = || {
            remaining(end).map(|r| r.min(Duration::from_secs(client.config.api_timeout_seconds)))
        };
        let path = format!("repos/{}/hooks", client.config.repository);
        let mut nonce = [0u8; 32];
        File::open("/dev/urandom")
            .and_then(|mut file| file.read_exact(&mut nonce))
            .map_err(|_| "cannot generate subscription secret")?;
        let secret = STANDARD.encode(nonce);
        let token = private_call(
            client,
            &[
                "auth".into(),
                "token".into(),
                "--hostname".into(),
                "github.com".into(),
            ],
            &[],
            bound()?,
        )?;
        let token = std::str::from_utf8(&token)
            .map_err(|_| "invalid GitHub token")?
            .trim();
        if token.is_empty() {
            return Err("no GitHub notification credential".into());
        }
        let body = json!({"name":"cli","active":false,"events":["workflow_run","pull_request","push"],
                    "config":{"content_type":"json","insecure_ssl":"0","secret":secret}});
        let args = [
            "api".into(),
            "-X".into(),
            "POST".into(),
            path.clone(),
            "--input".into(),
            "-".into(),
        ];
        let created = snapshot::response(&private_call(
            client,
            &args,
            body.to_string().as_bytes(),
            bound()?,
        )?)?;
        let id = created["id"]
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or("missing created hook ID")?;
        let item = format!("{path}/{id}");
        let expected_url = format!("https://api.github.com/{item}");
        if !super::created_subscription(
            created["name"].as_str().unwrap_or(""),
            created["url"].as_str().unwrap_or(""),
            &expected_url,
            id,
        ) {
            return Err("GitHub hook creation identity mismatch".into());
        }
        let operation = (|| {
            let api_end = Instant::now() + bound()?;
            let url = created["ws_url"]
                .as_str()
                .ok_or("missing subscription connection")?;
            let socket = socket(url, token, api_end, client.config.output_limit_bytes)?;
            let args = [
                "api".into(),
                "-X".into(),
                "PATCH".into(),
                item.clone(),
                "-F".into(),
                "active=true".into(),
            ];
            let activated = snapshot::response(&private_call(client, &args, &[], bound()?)?)?;
            if activated["id"] != id || activated["active"] != true {
                return Err("GitHub subscription activation failed".into());
            }
            Ok(Stream {
                socket,
                end,
                limit: client.config.output_limit_bytes,
            })
        })()
        .and_then(|mut stream| read(client, &mut stream));
        Owner { client, path, id }.cleanup()?;
        operation
    }
}
