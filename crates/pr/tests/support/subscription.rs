#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
verus! {
fn activated_hook_belongs_to_the_caller() {
    let mismatched = super::policy::activation_matches(111, Some(222), true);
    let inactive = super::policy::activation_matches(111, Some(111), false);
    assert(!mismatched && !inactive);
}
}

#[cfg(not(verus_keep_ghost))]
mod socket_tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;
    use tokio_tungstenite::tungstenite::protocol::Role;

    fn pair() -> (Relay, WebSocketStream<TcpStream>) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (client, server) = runtime.block_on(async {
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
                .await
                .unwrap();
            let client = TcpStream::connect(listener.local_addr().unwrap())
                .await
                .unwrap();
            let (server, _) = listener.accept().await.unwrap();
            (
                WebSocketStream::from_raw_socket(MaybeTlsStream::Plain(client), Role::Client, None)
                    .await,
                WebSocketStream::from_raw_socket(server, Role::Server, None).await,
            )
        });
        (
            Relay {
                runtime,
                socket: client,
                limit: 4096,
                key: hmac::Key::new(hmac::HMAC_SHA256, b"fixture"),
            },
            server,
        )
    }

    fn signed(key: &hmac::Key, body: &[u8]) -> Value {
        let mac = hmac::sign(key, body);
        let signature: String = mac.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        json!({"body": STANDARD.encode(body), "header": {"X-Hub-Signature-256":[format!("sha256={signature}")]}})
    }

    #[test]
    fn accepts_only_the_bounded_body_signed_for_this_caller() {
        let key = hmac::Key::new(hmac::HMAC_SHA256, b"fixture");
        let body = br#"{"action":"completed"}"#;
        let mut envelope = signed(&key, body);
        assert_eq!(
            delivery(&envelope, &key, body.len()).unwrap()["action"],
            "completed"
        );
        assert!(delivery(&envelope, &key, body.len() - 1).is_err());
        assert!(
            delivery(
                &envelope,
                &hmac::Key::new(hmac::HMAC_SHA256, b"other"),
                4096
            )
            .is_err()
        );
        envelope["body"] = json!(STANDARD.encode(b"{}"));
        assert!(delivery(&envelope, &key, 4096).is_err());
        assert_ne!(new_secret().unwrap(), new_secret().unwrap());
    }

    #[test]
    fn socket_delivery_acknowledges_the_frame_and_distinguishes_closure_from_deadline() {
        let (mut client, mut server) = pair();
        let envelope = signed(&client.key, br#"{"action":"completed"}"#);
        client
            .runtime
            .block_on(server.send(Message::text(envelope.to_string())))
            .unwrap();
        let mut receipt = json!({});
        let future = || Instant::now() + Duration::from_secs(2);
        assert_eq!(
            client.next(future(), &mut receipt).unwrap()["action"],
            "completed"
        );
        let ack = client.runtime.block_on(server.next()).unwrap().unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&ack.into_data()).unwrap()["Status"],
            200
        );
        client.runtime.block_on(server.close(None)).unwrap();
        assert!(client.next(future(), &mut receipt).is_err());
        assert!(receipt.get("notification_deadline_reached").is_none());
        let (mut waiting, _open_server) = pair();
        assert!(
            waiting
                .next(Instant::now() + Duration::from_millis(20), &mut receipt)
                .is_err()
        );
        assert_eq!(receipt["notification_deadline_reached"], true);
    }

    #[test]
    fn credentials_are_bound_to_the_github_wss_origin() {
        for url in [
            "ws://webhook-forwarder.github.com/x",
            "wss://webhook-forwarder.github.com.example.org/x",
            "wss://example.org/x",
        ] {
            assert!(Relay::connect(url, b"fixture", "secret", Instant::now(), 4096).is_err());
        }
    }
}
