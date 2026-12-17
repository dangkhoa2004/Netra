use super::*;

const MIN: Millis = 60_000;
const HOUR: Millis = 3_600_000;
const DAY: Millis = 86_400_000;
const T0: Millis = 1_766_000_000_000 - 1_766_000_000_000 % DAY; // a UTC midnight

fn app(name: &str) -> AppIdentity {
    AppIdentity::from_image_path(Some(&format!(r"C:\Apps\{name}.exe")), false)
}

fn net(a: &AppIdentity, at: Millis, p: Protocol, sent: u64, recv: u64) -> NetworkRecord {
    NetworkRecord {
        app: a.clone(),
        at,
        protocol: p,
        bytes_sent: sent,
        bytes_recv: recv,
    }
}

#[test]
fn migrates_and_reopens() {
    let dir = std::env::temp_dir().join(format!("netra-test-{}", std::process::id()));
    let path = dir.join("m.db");
    let _ = std::fs::remove_file(&path);
    let s = Store::open(&path).unwrap();
    assert_eq!(s.schema_version().unwrap(), 4);
    drop(s);
    let s = Store::open(&path).unwrap(); // idempotent
    assert_eq!(s.schema_version().unwrap(), 4);
    let mode: String = s
        .conn()
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
    drop(s);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn refuses_newer_schema() {
    // A database written by a future Netra (v99) must not be opened/downgraded.
    let mut c = rusqlite::Connection::open_in_memory().unwrap();
    c.execute_batch("CREATE TABLE schema_migrations(version INTEGER PRIMARY KEY, applied_at INTEGER); INSERT INTO schema_migrations VALUES (99, 0);").unwrap();
    assert!(migrate::run(&mut c).is_err());
}

#[test]
fn foreign_keys_enforced() {
    let s = Store::open_in_memory().unwrap();
    let r = s.conn().execute("INSERT INTO usage_sessions(application_id, pid, started_at, ended_at) VALUES (999, 1, 0, 1)", []);
    assert!(r.is_err());
}

#[test]
fn sessions_clip_at_midnight() {
    let mut s = Store::open_in_memory().unwrap();
    let code = app("Code");
    let b = Batch {
        sessions: vec![SessionRecord {
            app: code.clone(),
            pid: 1,
            started_at: T0 - 30 * MIN,
            ended_at: T0 + 45 * MIN,
        }],
        ..Default::default()
    };
    s.write(&b, T0).unwrap();
    assert_eq!(s.total_active_ms(T0 - DAY, T0).unwrap(), 30 * MIN);
    assert_eq!(s.total_active_ms(T0, T0 + DAY).unwrap(), 45 * MIN);
    let u = s.usage_by_app(T0 - DAY, T0 + DAY).unwrap();
    assert_eq!(
        (u[0].display_name.as_str(), u[0].active_ms),
        ("Code", 75 * MIN)
    );
}

#[test]
fn processes_of_one_exe_group_to_one_app() {
    let mut s = Store::open_in_memory().unwrap();
    let c = app("chrome");
    let b = Batch {
        sessions: vec![
            SessionRecord {
                app: c.clone(),
                pid: 10,
                started_at: T0,
                ended_at: T0 + MIN,
            },
            SessionRecord {
                app: c.clone(),
                pid: 11,
                started_at: T0 + 2 * MIN,
                ended_at: T0 + 3 * MIN,
            },
        ],
        ..Default::default()
    };
    s.write(&b, T0).unwrap();
    let n: i64 = s
        .conn()
        .query_row("SELECT COUNT(*) FROM applications", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
    assert_eq!(s.usage_by_app(T0, T0 + DAY).unwrap()[0].active_ms, 2 * MIN);
}

#[test]
fn network_accumulates_per_minute_and_excludes_tunnel() {
    let mut s = Store::open_in_memory().unwrap();
    let c = app("chrome");
    let warp =
        AppIdentity::from_image_path(Some(r"C:\Program Files\Cloudflare\warp-svc.exe"), true);
    for i in 0..3 {
        let b = Batch {
            network: vec![
                net(&c, T0 + i * 5_000, Protocol::Tcp, 100, 1_000),
                net(&c, T0 + i * 5_000, Protocol::Udp, 1, 10),
                net(&warp, T0 + i * 5_000, Protocol::Udp, 150, 1_200),
            ],
            ..Default::default()
        };
        s.write(&b, T0).unwrap();
    }
    let rows: i64 = s
        .conn()
        .query_row("SELECT COUNT(*) FROM network_minute", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 3); // chrome tcp, chrome udp, warp udp — same minute merged
    assert_eq!(s.network_totals(T0, T0 + DAY).unwrap(), (303, 3_030));
    let by_app = s.network_by_app(T0, T0 + DAY).unwrap();
    assert!(by_app.iter().any(|a| a.is_tunnel && a.bytes_recv == 3_600));
}

#[test]
fn connections_upsert_last_seen() {
    let mut s = Store::open_in_memory().unwrap();
    let c = app("chrome");
    let rec = |at| ConnectionRecord {
        app: c.clone(),
        pid: 5,
        protocol: Protocol::Tcp,
        local: ("192.168.1.2".into(), 50000),
        remote: ("142.250.1.1".into(), 443),
        seen_at: at,
        state: 5,
    };
    s.write(
        &Batch {
            connections: vec![rec(T0)],
            ..Default::default()
        },
        T0,
    )
    .unwrap();
    s.write(
        &Batch {
            connections: vec![rec(T0 + 10_000)],
            ..Default::default()
        },
        T0,
    )
    .unwrap();
    let v = s.recent_connections(10).unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!((v[0].first_seen_at, v[0].last_seen_at), (T0, T0 + 10_000));
    assert!(v[0].host.is_none());
}

#[test]
fn hostname_evidence_prefers_same_app() {
    let mut s = Store::open_in_memory().unwrap();
    let (c, other) = (app("chrome"), app("other"));
    let b = Batch {
        connections: vec![ConnectionRecord {
            app: c.clone(),
            pid: 5,
            protocol: Protocol::Tcp,
            local: ("::1".into(), 1),
            remote: ("2606:4700::1".into(), 443),
            seen_at: T0,
            state: 5,
        }],
        dns: vec![
            DnsRecord {
                app: Some(c.clone()),
                hostname: "a.example".into(),
                address: "2606:4700::1".into(),
                observed_at: T0 - 1000,
            },
            DnsRecord {
                app: Some(other),
                hostname: "b.example".into(),
                address: "2606:4700::1".into(),
                observed_at: T0,
            },
        ],
        ..Default::default()
    };
    s.write(&b, T0).unwrap();
    let h = s.recent_connections(1).unwrap()[0].host.clone().unwrap();
    assert_eq!(
        (h.hostname.as_str(), h.source.as_str(), h.same_app),
        ("a.example", "dns_etw", true)
    );
}

#[test]
fn retention_rolls_up_without_losing_bytes() {
    let mut s = Store::open_in_memory().unwrap();
    let c = app("chrome");
    let now = T0 + 40 * DAY;
    let mut network = Vec::new();
    for m in 0..(3 * 60) {
        network.push(net(&c, T0 + m * MIN, Protocol::Tcp, 1, 2)); // 3 old hours
    }
    network.push(net(&c, now - HOUR, Protocol::Tcp, 7, 7)); // recent, must stay minute-level
    s.write(
        &Batch {
            network,
            ..Default::default()
        },
        T0,
    )
    .unwrap();
    let before = s.network_totals(0, i64::MAX).unwrap();
    loop {
        if !s.cleanup_step(&Retention::default(), now).unwrap().more {
            break;
        }
    }
    assert_eq!(s.network_totals(0, i64::MAX).unwrap(), before);
    let (m, h): (i64, i64) = s
        .conn()
        .query_row(
            "SELECT (SELECT COUNT(*) FROM network_minute), (SELECT COUNT(*) FROM network_hour)",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((m, h), (1, 3));
}

#[test]
fn retention_deletes_old_connections() {
    let mut s = Store::open_in_memory().unwrap();
    let c = app("chrome");
    let mk = |port, at| ConnectionRecord {
        app: c.clone(),
        pid: 5,
        protocol: Protocol::Tcp,
        local: ("10.0.0.2".into(), port),
        remote: ("1.1.1.1".into(), 443),
        seen_at: at,
        state: 5,
    };
    s.write(
        &Batch {
            connections: vec![mk(1, T0), mk(2, T0 + 40 * DAY)],
            ..Default::default()
        },
        T0,
    )
    .unwrap();
    s.cleanup_step(&Retention::default(), T0 + 41 * DAY)
        .unwrap();
    assert_eq!(s.recent_connections(10).unwrap().len(), 1);
}

#[test]
fn backup_round_trip() {
    let mut s = Store::open_in_memory().unwrap();
    s.write(
        &Batch {
            sessions: vec![SessionRecord {
                app: app("x"),
                pid: 1,
                started_at: T0,
                ended_at: T0 + MIN,
            }],
            ..Default::default()
        },
        T0,
    )
    .unwrap();
    let path = std::env::temp_dir().join(format!("netra-backup-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    s.backup_to(&path).unwrap();
    let r = Store::open(&path).unwrap();
    assert!(r.check_integrity().unwrap());
    assert_eq!(r.total_active_ms(T0, T0 + DAY).unwrap(), MIN);
    drop(r);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn key_queries_use_indexes() {
    let s = Store::open_in_memory().unwrap();
    let plan = |sql: &str| -> String {
        let mut st = s
            .conn()
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap();
        st.query_map([], |r| r.get::<_, String>(3))
            .unwrap()
            .map(|x| x.unwrap())
            .collect::<Vec<_>>()
            .join(" | ")
    };
    assert!(
        plan("SELECT * FROM usage_sessions WHERE started_at < 1 AND ended_at > 0")
            .contains("INDEX")
    );
    assert!(
        plan("SELECT * FROM connections WHERE remote_address = 'x'").contains("connections_remote")
    );
    assert!(
        plan("SELECT * FROM dns_observations WHERE address = 'x' ORDER BY observed_at DESC")
            .contains("dns_observations_addr")
    );
    assert!(
        plan("SELECT * FROM network_minute WHERE bucket_start >= 0 AND bucket_start < 1")
            .contains("network_minute_bucket")
    );
}

#[test]
fn settings_round_trip() {
    let s = Store::open_in_memory().unwrap();
    assert_eq!(s.get_setting("k").unwrap(), None);
    s.set_setting("k", "1").unwrap();
    s.set_setting("k", "2").unwrap();
    assert_eq!(s.get_setting("k").unwrap().as_deref(), Some("2"));
}

#[test]
fn shed_keeps_sessions_and_bytes() {
    let a = app("a");
    let mut b = Batch::default();
    b.sessions.push(SessionRecord {
        app: a.clone(),
        pid: 1,
        started_at: 0,
        ended_at: 1,
    });
    b.network.push(net(&a, 0, Protocol::Tcp, 1, 1));
    for i in 0..10 {
        b.dns.push(DnsRecord {
            app: None,
            hostname: "h".into(),
            address: i.to_string(),
            observed_at: 0,
        });
        b.connections.push(ConnectionRecord {
            app: a.clone(),
            pid: 1,
            protocol: Protocol::Tcp,
            local: ("l".into(), i),
            remote: ("r".into(), 1),
            seen_at: 0,
            state: 5,
        });
    }
    assert_eq!(b.shed(5), 17);
    assert_eq!(
        (
            b.sessions.len(),
            b.network.len(),
            b.dns.len(),
            b.connections.len()
        ),
        (1, 1, 0, 3)
    );
}

#[test]
fn read_only_open_cannot_write_and_series_buckets() {
    let path = std::env::temp_dir().join(format!("netra-ro-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut w = Store::open(&path).unwrap();
    let c = app("chrome");
    let warp = AppIdentity::from_image_path(Some(r"C:\w\warp-svc.exe"), true);
    w.write(
        &Batch {
            network: vec![
                net(&c, T0, Protocol::Tcp, 1, 10),
                net(&c, T0 + 30 * MIN, Protocol::Tcp, 2, 20),
                net(&c, T0 + 70 * MIN, Protocol::Udp, 4, 40),
                net(&warp, T0, Protocol::Udp, 100, 100),
            ],
            sessions: vec![SessionRecord {
                app: c.clone(),
                pid: 1,
                started_at: T0 - MIN,
                ended_at: T0 + MIN,
            }],
            ..Default::default()
        },
        T0,
    )
    .unwrap();
    let r = Store::open_read_only(&path).unwrap();
    assert!(r.set_setting("x", "y").is_err());
    let pts = r.network_series(T0, T0 + DAY, HOUR).unwrap();
    assert_eq!(
        pts.iter()
            .map(|p| (p.bucket_start, p.bytes_recv))
            .collect::<Vec<_>>(),
        vec![(T0, 30), (T0 + HOUR, 40)]
    );
    let s = r.sessions_in_range(T0, T0 + DAY, 10).unwrap();
    assert_eq!((s[0].started_at, s[0].ended_at), (T0, T0 + MIN));
    drop((w, r));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn session_checkpoints_update_in_place() {
    let mut s = Store::open_in_memory().unwrap();
    let c = app("code");
    let rec = |end| Batch {
        sessions: vec![SessionRecord {
            app: c.clone(),
            pid: 1,
            started_at: T0,
            ended_at: end,
        }],
        ..Default::default()
    };
    s.write(&rec(T0 + 5_000), T0).unwrap();
    s.write(&rec(T0 + 10_000), T0).unwrap();
    assert_eq!(s.total_active_ms(T0, T0 + DAY).unwrap(), 10_000);
    s.write(&rec(T0 + 7_000), T0).unwrap(); // final close trimmed by idle
    assert_eq!(s.total_active_ms(T0, T0 + DAY).unwrap(), 7_000);
    let n: i64 = s
        .conn()
        .query_row("SELECT COUNT(*) FROM usage_sessions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
}

fn conn_rec(
    a: &AppIdentity,
    pid: u32,
    lport: u16,
    remote: &str,
    rport: u16,
    at: Millis,
) -> ConnectionRecord {
    ConnectionRecord {
        app: a.clone(),
        pid,
        protocol: Protocol::Tcp,
        local: ("10.0.0.2".into(), lport),
        remote: (remote.into(), rport),
        seen_at: at,
        state: 5,
    }
}

fn explorer_fixture() -> (Store, AppIdentity, AppIdentity) {
    let mut s = Store::open_in_memory().unwrap();
    let (chrome, discord) = (app("chrome"), app("discord"));
    let b = Batch {
        sessions: vec![
            SessionRecord {
                app: chrome.clone(),
                pid: 1,
                started_at: T0 - 30 * MIN,
                ended_at: T0 + 90 * MIN,
            },
            SessionRecord {
                app: discord.clone(),
                pid: 2,
                started_at: T0 + 2 * HOUR,
                ended_at: T0 + 2 * HOUR + 10 * MIN,
            },
        ],
        network: vec![
            net(&chrome, T0 + 5 * MIN, Protocol::Tcp, 100, 1_000),
            net(&chrome, T0 + 65 * MIN, Protocol::Udp, 10, 500),
            net(&discord, T0 + 2 * HOUR, Protocol::Udp, 7, 70),
        ],
        connections: vec![
            conn_rec(&chrome, 1, 50001, "142.250.1.1", 443, T0 + MIN),
            conn_rec(&chrome, 1, 50002, "2607:6bc0::10", 443, T0 + 2 * MIN),
            conn_rec(&discord, 2, 50003, "162.159.1.1", 3478, T0 + 2 * HOUR),
            conn_rec(&discord, 2, 50004, "162.159.1.1", 443, T0 + 2 * HOUR + MIN),
        ],
        dns: vec![DnsRecord {
            app: Some(chrome.clone()),
            hostname: "www.google.com".into(),
            address: "142.250.1.1".into(),
            observed_at: T0,
        }],
        interfaces: vec![],
    };
    s.write(&b, T0).unwrap();
    (s, chrome, discord)
}

fn filter() -> ConnectionFilter {
    ConnectionFilter {
        from: T0 - DAY,
        to: T0 + DAY,
        app_id: None,
        protocol: None,
        family: None,
        seen_since: None,
        search: None,
        sort: ConnSort::LastSeen,
        desc: true,
        limit: 100,
        offset: 0,
    }
}

#[test]
fn series_splits_sessions_across_buckets() {
    let (s, _, _) = explorer_fixture();
    let edges = [T0 - HOUR, T0, T0 + HOUR, T0 + 2 * HOUR, T0 + 3 * HOUR];
    let b = s.series(&edges, None).unwrap();
    assert_eq!(
        b.iter().map(|x| x.active_ms / MIN).collect::<Vec<_>>(),
        vec![30, 60, 30, 10]
    );
    assert_eq!(
        b.iter().map(|x| x.bytes_recv).collect::<Vec<_>>(),
        vec![0, 1_000, 500, 70]
    );
    let chrome_id = s.app_summaries(T0 - DAY, T0 + DAY).unwrap()[0].application_id;
    let only = s.series(&edges, Some(chrome_id)).unwrap();
    assert_eq!(only[3].active_ms, 0);
    assert!(s.series(&[T0, T0], None).is_err());
}

#[test]
fn app_summaries_combine_usage_network_connections() {
    let (s, _, _) = explorer_fixture();
    let v = s.app_summaries(T0, T0 + DAY).unwrap();
    assert_eq!(v[0].display_name, "chrome");
    assert_eq!(
        (v[0].active_ms, v[0].bytes_recv, v[0].connections),
        (90 * MIN, 1_500, 2)
    );
    assert_eq!(v[1].display_name, "discord");
    assert_eq!(v[1].last_activity_at, Some(T0 + 2 * HOUR + 10 * MIN));
    let info = s.app_info(v[0].application_id).unwrap().unwrap();
    assert_eq!(info.exe_name, "chrome.exe");
    assert!(s.app_info(9999).unwrap().is_none());
    let proto = s.network_by_protocol(T0, T0 + DAY, None).unwrap();
    assert_eq!(
        (
            proto[0].protocol,
            proto[0].bytes_recv,
            proto[1].protocol,
            proto[1].bytes_recv
        ),
        ("tcp", 1_000, "udp", 570)
    );
    let sess = s
        .session_rows(T0, T0 + DAY, Some(v[0].application_id), 10)
        .unwrap();
    assert_eq!((sess.len(), sess[0].started_at), (1, T0)); // clipped to range
}

#[test]
fn connection_search_filters_and_paging() {
    let (s, chrome, _) = explorer_fixture();
    let q = |f: ConnectionFilter| s.query_connections(&f).unwrap();
    assert_eq!(q(filter()).total, 4);
    let by = |t: &str| {
        q(ConnectionFilter {
            search: Some(t.into()),
            ..filter()
        })
        .rows
        .into_iter()
        .map(|r| r.remote_address)
        .collect::<Vec<_>>()
    };
    assert_eq!(by("142.250"), vec!["142.250.1.1"]); // IP prefix
    assert_eq!(by("WWW.GOOGLE"), vec!["142.250.1.1"]); // hostname prefix, case-insensitive
    assert_eq!(by("3478"), vec!["162.159.1.1"]); // port
    assert_eq!(by("disc").len(), 2); // app name contains
    assert_eq!(by("%").len(), 0); // LIKE wildcard escaped
    assert_eq!(by("'; DROP TABLE connections; --").len(), 0); // bound parameter, harmless
    assert_eq!(q(filter()).total, 4);
    assert_eq!(
        q(ConnectionFilter {
            family: Some(IpFamily::V6),
            ..filter()
        })
        .total,
        1
    );
    assert_eq!(
        q(ConnectionFilter {
            seen_since: Some(T0 + HOUR),
            ..filter()
        })
        .total,
        2
    );
    let page = q(ConnectionFilter {
        sort: ConnSort::Port,
        desc: false,
        limit: 2,
        offset: 2,
        ..filter()
    });
    assert_eq!(
        (page.total, page.rows.len(), page.rows[1].remote_port),
        (4, 2, 3478)
    );
    let first = &q(ConnectionFilter {
        search: Some("142.250".into()),
        ..filter()
    })
    .rows[0];
    let h = first.host.clone().unwrap();
    assert_eq!(
        (h.hostname.as_str(), h.same_app, first.display_name.as_str()),
        ("www.google.com", true, chrome.display_name.as_str())
    );
    assert!(
        s.query_connections(&ConnectionFilter {
            limit: 0,
            ..filter()
        })
        .is_err()
    );
    assert!(
        s.query_connections(&ConnectionFilter {
            protocol: Some(7),
            ..filter()
        })
        .is_err()
    );
}

#[test]
fn destinations_group_by_address() {
    let (s, _, _) = explorer_fixture();
    let d = s.destinations(T0 - DAY, T0 + DAY, None, 10).unwrap();
    assert_eq!(
        (
            d[0].remote_address.as_str(),
            d[0].connections,
            d[0].ports.clone()
        ),
        ("162.159.1.1", 2, vec![443, 3478])
    );
    let g = d
        .iter()
        .find(|x| x.remote_address == "142.250.1.1")
        .unwrap();
    assert_eq!(g.host.as_ref().unwrap().hostname, "www.google.com");
}

#[test]
fn new_destinations_reported_once_per_app_and_address() {
    let mut s = Store::open_in_memory().unwrap();
    let c = app("chrome");
    let out = s
        .write(
            &Batch {
                connections: vec![
                    conn_rec(&c, 1, 1, "1.1.1.1", 443, T0),
                    conn_rec(&c, 1, 2, "1.1.1.1", 80, T0),
                ],
                ..Default::default()
            },
            T0,
        )
        .unwrap();
    assert_eq!(out.new_destinations.len(), 1);
    assert_eq!(out.new_destinations[0].remote_address, "1.1.1.1");
    let out = s
        .write(
            &Batch {
                connections: vec![
                    conn_rec(&c, 1, 3, "1.1.1.1", 443, T0 + MIN),
                    conn_rec(&c, 1, 4, "8.8.8.8", 53, T0 + MIN),
                ],
                ..Default::default()
            },
            T0,
        )
        .unwrap();
    assert_eq!(
        out.new_destinations
            .iter()
            .map(|d| d.remote_address.as_str())
            .collect::<Vec<_>>(),
        vec!["8.8.8.8"]
    );
    // Unresolved processes never produce "new destination" findings.
    let out = s
        .write(
            &Batch {
                connections: vec![conn_rec(
                    &AppIdentity::unresolved(),
                    0,
                    5,
                    "9.9.9.9",
                    443,
                    T0,
                )],
                ..Default::default()
            },
            T0,
        )
        .unwrap();
    assert!(out.new_destinations.is_empty());
}

#[test]
fn alerts_lifecycle() {
    let (s, _, _) = explorer_fixture();
    let app_id = s.app_summaries(T0 - DAY, T0 + DAY).unwrap()[0].application_id;
    assert_eq!(
        s.last_alert_at("network_spike", Some(app_id)).unwrap(),
        None
    );
    s.insert_alert(
        "network_spike",
        Some(app_id),
        "Unusual network activity",
        "chrome above 10 MB/s",
        T0,
    )
    .unwrap();
    s.insert_alert("new_destination", None, "t", "d", T0 + 1)
        .unwrap();
    assert_eq!(
        s.last_alert_at("network_spike", Some(app_id)).unwrap(),
        Some(T0)
    );
    assert_eq!(s.unread_alerts().unwrap(), 2);
    let l = s.list_alerts(10).unwrap();
    assert_eq!(
        (l[0].kind.as_str(), l[1].display_name.as_deref()),
        ("new_destination", Some("chrome"))
    );
    assert_eq!(s.mark_alerts_read(T0 + 5).unwrap(), 2);
    assert_eq!(s.unread_alerts().unwrap(), 0);
}

#[test]
fn clear_scopes_are_independent() {
    let (mut s, _, _) = explorer_fixture();
    s.set_setting("monitoring.usage", "false").unwrap();
    s.clear(ClearScope::Connections).unwrap();
    assert_eq!(s.count_connections(0, i64::MAX).unwrap(), 0);
    assert!(s.total_active_ms(0, i64::MAX).unwrap() > 0);
    s.clear(ClearScope::Usage).unwrap();
    assert_eq!(s.total_active_ms(0, i64::MAX).unwrap(), 0);
    assert!(s.network_totals(0, i64::MAX).unwrap().1 > 0);
    s.clear(ClearScope::All).unwrap();
    assert_eq!(s.network_totals(0, i64::MAX).unwrap(), (0, 0));
    assert!(s.app_summaries(0, i64::MAX).unwrap().is_empty());
    assert_eq!(
        s.get_setting("monitoring.usage").unwrap().as_deref(),
        Some("false")
    ); // settings kept
}

#[test]
fn global_search_and_export() {
    let (s, _, _) = explorer_fixture();
    let r = s.search("chro", 10).unwrap();
    assert_eq!(r.apps[0].display_name, "chrome");
    assert_eq!(
        s.search("WWW.goo", 10).unwrap().hosts[0].hostname,
        "www.google.com"
    );
    assert_eq!(s.search("162.159", 10).unwrap().addresses[0].connections, 2);
    assert_eq!(s.search("3478", 10).unwrap().ports[0].port, 3478);
    assert_eq!(s.search("", 10).unwrap(), SearchResults::default());

    let mut rows = Vec::new();
    let n = s
        .export(ExportKind::Connections, T0 - DAY, T0 + DAY, &mut |c| {
            rows.push(c.to_vec());
            Ok(())
        })
        .unwrap();
    assert_eq!(n, 4);
    assert_eq!(rows[0].len(), ExportKind::Connections.headers().len());
    assert_eq!(rows[0][11], Cell::Text("www.google.com".into()));
    assert!(matches!(rows[0][8], Cell::Time(_)));
    let n = s
        .export(ExportKind::Usage, T0, T0 + DAY, &mut |_| Ok(()))
        .unwrap();
    assert_eq!(n, 2);
}

#[test]
fn retention_reads_settings_with_bounds() {
    let s = Store::open_in_memory().unwrap();
    assert_eq!(s.retention().unwrap(), Retention::default());
    s.set_setting("retention.connection_days", "7").unwrap();
    s.set_setting("retention.hour_network_days", "0").unwrap(); // out of bounds -> default
    s.set_setting("retention.session_days", "90").unwrap();
    let r = s.retention().unwrap();
    assert_eq!(
        (r.connection_days, r.hour_network_days, r.session_days),
        (7, 365, Some(90))
    );
}

#[test]
fn interface_minutes_accumulate_and_split_physical_vpn() {
    let mut s = Store::open_in_memory().unwrap();
    let rec = |key: &str, kind: &'static str, at, sent, recv| InterfaceRecord {
        key: key.into(),
        name: key.into(),
        kind,
        at,
        bytes_sent: sent,
        bytes_recv: recv,
    };
    s.write(
        &Batch {
            interfaces: vec![
                rec("eth", "physical", T0, 10, 100),
                rec("warp", "vpn", T0, 8, 90),
            ],
            ..Default::default()
        },
        T0,
    )
    .unwrap();
    s.write(
        &Batch {
            interfaces: vec![
                rec("eth", "physical", T0 + 5_000, 5, 50),
                rec("eth", "physical", T0 + HOUR, 1, 1),
            ],
            ..Default::default()
        },
        T0,
    )
    .unwrap();
    let tot = s.interface_totals(T0, T0 + DAY).unwrap();
    let eth = tot.iter().find(|t| t.iface_key == "eth").unwrap();
    assert_eq!(
        (eth.kind.as_str(), eth.bytes_sent, eth.bytes_recv),
        ("physical", 16, 151)
    );
    let series = s.interface_series(&[T0, T0 + HOUR, T0 + 2 * HOUR]).unwrap();
    assert_eq!(
        (
            series[0].physical_recv,
            series[0].vpn_recv,
            series[1].physical_recv
        ),
        (150, 90, 1)
    );
    s.clear(ClearScope::Network).unwrap();
    assert!(s.interface_totals(0, i64::MAX).unwrap().is_empty());
}
