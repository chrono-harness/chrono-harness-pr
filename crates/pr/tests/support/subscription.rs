#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
verus! {
fn independent_cleanup_ids() {
    let caller_1 = super::policy::created_subscription("cli","a","a",11);
    let caller_2 = super::policy::created_subscription("cli","b","b",22);
    proof { reveal_strlit("cli"); }
    assert(caller_1 && caller_2);
}
}

#[cfg(not(verus_keep_ghost))]
mod native {
    use super::*;
    use std::{fs, net::TcpListener, sync::mpsc};
    use tungstenite::protocol::Role;

    fn socket_pair(end: Instant) -> (DeadlineTcp, TcpStream) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let tcp = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let peer = listener.accept().unwrap().0;
        (DeadlineTcp { tcp, end }, peer)
    }

    #[test]
    fn socket_fragments_do_not_renew_the_deadline() {
        let (mut socket, mut peer) = socket_pair(Instant::now() + Duration::from_secs(5));
        peer.write_all(b"ab").unwrap();
        let mut byte = [0];
        socket.read_exact(&mut byte).unwrap();
        assert_eq!(&byte, b"a");
        socket.end = Instant::now();
        assert_eq!(
            socket.read(&mut byte).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        assert_eq!(
            socket.write(b"c").unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
    }

    fn scripted_subscription(
        id: u64,
        activation: Value,
        expected_error: &str,
        on_read: impl FnOnce(),
    ) -> String {
        let root = tempfile::tempdir().unwrap();
        let repo = "example/host";
        let url = format!("https://api.github.com/repos/{repo}/hooks/{id}");
        let steps = json!([
            {"prefix":["auth","token"],"stdout":"fixture"},
            {"prefix":["api","-X"],"stdout":json!({"name":"cli","id":id,"url":url,"ws_url":"fixture"}).to_string()},
            activation,
            {"prefix":["api","-X"]}
        ]);
        fs::write(root.path().join("steps.json"), steps.to_string()).unwrap();
        let gh = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("chrono-pr-test-gh");
        let mut client = Client {
            root: root.path().into(),
            started: Instant::now(),
            budget: Duration::from_secs(10),
            executable: gh.to_str().unwrap().into(),
            env: Default::default(),
            result: json!({}),
            config: crate::Config {
                schema: "chrono-pr-config/v3".into(),
                repository: repo.into(),
                base: "dev".into(),
                gh: "chrono-pr-test-gh".into(),
                gh_app: None,
                worktree_origin: None,
                required_checks: vec!["check".into()],
                api_timeout_seconds: 5,
                watch_timeout_seconds: 10,
                watch_interval_seconds: None,
                output_limit_bytes: 4096,
            },
        };
        let (socket, peer) = socket_pair(client.started + client.budget);
        let result = with_connector(
            &mut client,
            |_, _, _, _, _, _| {
                Ok(WebSocket::from_raw_socket(
                    MaybeTlsStream::Plain(socket),
                    Role::Client,
                    None,
                ))
            },
            |client, stream| {
                on_read();
                drop(peer);
                stream.next(&mut client.result)
            },
        );
        assert_eq!(result.unwrap_err(), expected_error);
        assert!(client.result.get("notification_deadline_reached").is_none());
        let calls: Vec<Value> = fs::read_to_string(root.path().join("calls.jsonl"))
            .unwrap()
            .lines()
            .map(|row| serde_json::from_str(row).unwrap())
            .collect();
        assert_eq!(calls.len(), 4);
        assert_eq!(
            calls[2]["args"],
            json!([
                "api",
                "-X",
                "PATCH",
                format!("repos/{repo}/hooks/{id}"),
                "--input",
                "-"
            ])
        );
        assert_eq!(
            calls[3]["args"],
            json!(["api", "-X", "DELETE", format!("repos/{repo}/hooks/{id}")])
        );
        let create: Value = serde_json::from_str(calls[1]["stdin"].as_str().unwrap()).unwrap();
        assert_eq!(create["config"]["url"], "");
        assert_eq!(create["active"], false);
        let activate: Value = serde_json::from_str(calls[2]["stdin"].as_str().unwrap()).unwrap();
        assert_eq!(activate, json!({"active": true}));
        create["config"]["secret"].as_str().unwrap().to_owned()
    }

    #[test]
    fn patch_validation_error_reports_only_public_codes_and_deletes_owned_hook() {
        let activation = json!({"prefix":["api","-X"],"exit":1,
            "stdout":include_str!("../fixtures/hook-validation.json")});
        scripted_subscription(
            42,
            activation,
            "subscription PATCH unavailable (HTTP Some(422)); active: invalid",
            || panic!("a rejected activation cannot read events"),
        );
    }

    #[test]
    fn two_active_callers_receive_eof_and_delete_only_their_own_hook() {
        let (first_send, first_recv) = mpsc::channel();
        let (second_send, second_recv) = mpsc::channel();
        let run = |id: u64, active: mpsc::Sender<()>, peer_active: mpsc::Receiver<()>| {
            let activation =
                json!({"prefix":["api","-X"],"stdout":json!({"id":id,"active":true}).to_string()});
            scripted_subscription(id, activation, "GitHub notification stream closed", || {
                active.send(()).unwrap();
                peer_active.recv_timeout(Duration::from_secs(5)).unwrap();
            })
        };
        std::thread::scope(|scope| {
            let first = scope.spawn(move || run(11, first_send, second_recv));
            let second = scope.spawn(move || run(22, second_send, first_recv));
            assert_ne!(first.join().unwrap(), second.join().unwrap());
        });
    }
}
