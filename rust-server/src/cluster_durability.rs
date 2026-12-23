//! Shared admission and post-commit barrier for candidate cluster transactions.
//! This is an observation of PostgreSQL, never a distributed fencing lease.
//! The controller must authenticate the node mapping and control PG settings.
use postgres::{Client, GenericClient, Transaction};
use std::time::{Duration, Instant};
type Result<T> = std::result::Result<T, super::BoxError>;

// PostgreSQL already validates the GUC. Parse the count, never infer it from
// sync_state: ANY 1 (a,b) can mark *both* senders as quorum candidates.
fn configured_count(setting: &str) -> Option<i64> {
    let value = setting.trim();
    if value.is_empty() {
        return None;
    }
    let Some((prefix, list)) = value.split_once('(') else {
        return (!value.contains(')')).then_some(1);
    };
    if list.strip_suffix(')')?.trim().is_empty() {
        return None;
    }
    let parts: Vec<_> = prefix.split_ascii_whitespace().collect();
    let n = match parts.as_slice() {
        [n] => *n,
        [mode, n] if mode.eq_ignore_ascii_case("any") || mode.eq_ignore_ascii_case("first") => *n,
        _ => return None,
    };
    n.parse::<i32>().ok().filter(|n| *n > 0).map(i64::from)
}

struct Status {
    recovery: bool,
    configured: Option<i64>,
    senders: i64,
    distinct: i64,
    secure: i64,
    applied: i64,
}

impl Status {
    fn sufficient(&self, required: i32) -> bool {
        !self.recovery
            && (1..=16).contains(&required)
            && self
                .configured
                .is_some_and(|n| n >= i64::from(required) && self.senders >= n && self.applied >= n)
            && self.senders == self.distinct
            && self.senders == self.secure
    }
}

// One statement for the sender set, TLS and replay. A plaintext or ambiguous
// eligible sender may take part in the commit, so do not simply filter it out.
fn status(db: &mut impl GenericClient, lsn: Option<&str>) -> Result<Status> {
    let row = db.query_one("SELECT pg_is_in_recovery(), current_setting('synchronous_standby_names'),
        count(*), count(DISTINCT NULLIF(lower(btrim(r.application_name)),'')),
        count(*) FILTER (WHERE s.ssl IS TRUE),
        count(*) FILTER (WHERE r.replay_lsn IS NOT NULL AND ($1::text IS NULL OR r.replay_lsn >= $1::text::pg_lsn))
        FROM pg_stat_replication r LEFT JOIN pg_stat_ssl s USING(pid)
        WHERE r.state='streaming' AND r.sync_state IN ('sync','quorum')", &[&lsn])?;
    Ok(Status {
        recovery: row.get(0),
        configured: configured_count(row.get(1)),
        senders: row.get(2),
        distinct: row.get(3),
        secure: row.get(4),
        applied: row.get(5),
    })
}

pub(super) fn available(tx: &mut Transaction<'_>, required: i32) -> Result<bool> {
    Ok(status(tx, None)?.sufficient(required))
}

pub(super) fn require_sync(tx: &mut Transaction<'_>, required: i32) -> Result<()> {
    if !available(tx, required)? {
        return Err("Synchronous TLS quorum unavailable".into());
    }
    Ok(())
}

// An interrupted synchronous wait can return after local commit. Check a
// conservative upper bound even for a duplicate receipt. Allow two normal
// 10-second standby status intervals, never retry a write in this loop.
pub(super) fn confirm_replay(db: &mut Client, required: i32) -> Result<()> {
    let lsn: String = db
        .query_one("SELECT pg_current_wal_insert_lsn()::text", &[])?
        .get(0);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if status(db, Some(&lsn))?.sufficient(required) {
            return Ok(());
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        std::thread::sleep(remaining.min(Duration::from_millis(100)));
    }
    Err("Synchronous TLS replay unconfirmed, retain pending state and reread authority".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protection_is_a_configured_threshold_not_a_sender_count() {
        for s in ["a,b", "*", "ANY 1 (a,b)", "1 (a, b)"] {
            assert_eq!(configured_count(s), Some(1));
        }
        for s in ["ANY 2 (a,b,c)", " first 2(a,b)", "2 (a,b)"] {
            assert_eq!(configured_count(s), Some(2));
        }
        for s in ["", "ANY 0 (a)", "ANY (a,b)", "FIRST 2 ()", "2 (a"] {
            assert_eq!(configured_count(s), None);
        }
        let good = || Status {
            recovery: false,
            configured: Some(2),
            senders: 3,
            distinct: 3,
            secure: 3,
            applied: 2,
        };
        assert!(good().sufficient(2));
        assert!(!good().sufficient(0));
        for bad in [
            Status {
                configured: Some(1),
                ..good()
            },
            Status {
                secure: 2,
                ..good()
            },
            Status {
                distinct: 2,
                ..good()
            },
            Status {
                recovery: true,
                ..good()
            },
            Status {
                applied: 1,
                ..good()
            },
            Status {
                configured: Some(3),
                ..good()
            },
        ] {
            assert!(!bad.sufficient(2));
        }
    }
}

#[cfg(all(test, unix))]
mod physical {
    use super::*;
    use crate::cluster::peer;
    use multi_backup_core::{
        cluster_control::{decide, next_generation, Membership, Observation, Policy},
        cluster_transport::{peer_public_key, sign_peer, Channel, PeerEnvelope},
    };
    use sha2::{Digest, Sha256};

    fn connect() -> Client {
        let socket = std::env::var("MB_OFFLINE_TEST_SOCKET").unwrap();
        assert!(socket.starts_with("/tmp/") && socket.ends_with("/primary-sock"));
        let mut db = Client::connect(
            &format!("host={socket} port=25432 dbname=postgres sslmode=disable connect_timeout=5"),
            postgres::NoTls,
        )
        .unwrap();
        db.batch_execute("SET synchronous_commit=remote_apply; SET statement_timeout='30s'; SET lock_timeout='10s'").unwrap();
        db
    }

    #[test]
    #[ignore = "requires isolated PostgreSQL with externally controlled standby faults"]
    fn quorum_probe() {
        let mut db = connect();
        let mut tx = db.transaction().unwrap();
        let s = status(&mut tx, None).unwrap();
        let admitted = require_sync(&mut tx, 2).is_ok();
        match std::env::var("MB_HA_CASE").unwrap().as_str() {
            "weakened" => {
                assert_eq!((s.configured, s.secure, s.senders), (Some(1), 2, 2));
                assert!(!admitted);
            }
            "missing" => {
                assert_eq!((s.configured, s.secure, s.senders), (Some(2), 1, 1));
                assert!(!admitted);
            }
            "paused" => {
                assert!(admitted);
                let lsn: String = tx
                    .query_one("SELECT pg_current_wal_insert_lsn()::text", &[])
                    .unwrap()
                    .get(0);
                assert!(!status(&mut tx, Some(&lsn)).unwrap().sufficient(2));
            }
            "healthy" => {
                assert!(admitted);
                tx.rollback().unwrap();
                confirm_replay(&mut db, 2).unwrap();
            }
            _ => panic!("Unknown lab state"),
        }
    }

    fn session(n: usize) -> Client {
        assert!(matches!(n, 5 | 7));
        let mut db = connect();
        db.batch_execute(&format!("SET search_path TO mb_cohort_{n}"))
            .unwrap();
        db
    }

    fn beat(n: usize, i: usize, epoch: u64, sequence: u64) -> Result<()> {
        let mut db = session(n);
        let now: i64 = db
            .query_one(
                "SELECT floor(extract(epoch FROM clock_timestamp()))::bigint",
                &[],
            )?
            .get(0);
        let mut env = PeerEnvelope {
            cluster: "lab".into(),
            sender: format!("n{i}"),
            recipient: format!("n{}", (i + 1) % n),
            boot_id: format!("boot{i}"),
            epoch,
            channel: Channel::Heartbeat,
            sequence,
            issued_at: now as u64,
            body_sha256: hex::encode(Sha256::digest(b"")),
            signature: String::new(),
        };
        sign_peer(&mut env, &[i as u8 + 1; 32])?;
        peer::heartbeat(&mut db, &env.recipient, &format!("{i:064x}"), &env, b"")
    }

    // Distinct signed identities and DB sessions. The release classification,
    // certificate pins and external writer-fence decision are test inputs.
    // The CAS below is fixture-only. It does not activate a live controller.
    #[test]
    #[ignore = "requires isolated PostgreSQL primary and two physical standbys"]
    fn rolling_cohorts() {
        let policy = Policy {
            releases: [("0.1.0".into(), 1), ("0.2.0".into(), 2)].into(),
            upgrade_stable_secs: 5,
            ..Policy::default()
        };
        for n in [5, 7] {
            let needed = policy.quorum(n);
            let mut db = connect();
            db.batch_execute(&format!(
                "CREATE SCHEMA mb_cohort_{n}; SET search_path TO mb_cohort_{n}"
            ))
            .unwrap();
            db.batch_execute(peer::SCHEMA).unwrap();
            db.execute("INSERT INTO mb_peer_control VALUES(true,'lab',1,2)", &[])
                .unwrap();
            let m = Membership {
                epoch: 1,
                active_generation: 1,
                voters: (0..n).map(|i| format!("n{i}")).collect(),
            };
            for i in 0..n {
                let key = peer_public_key(&[i as u8 + 1; 32]).unwrap().to_vec();
                db.execute(
                    "INSERT INTO mb_peer_enrolled VALUES($1,$2,1,$3,$4,true)",
                    &[
                        &format!("n{i}"),
                        &format!("boot{i}"),
                        &key,
                        &format!("{i:064x}"),
                    ],
                )
                .unwrap();
            }
            let mut observations: Vec<Observation> = Vec::new();
            for sequence in [1, 2] {
                std::thread::scope(|s| {
                    for i in 0..n {
                        s.spawn(move || beat(n, i, 1, sequence).unwrap());
                    }
                });
                let rows = db
                    .query(
                        "SELECT sender, floor(extract(epoch FROM received_at))::bigint
                    FROM mb_peer_heartbeat WHERE epoch=1 AND sequence=$1 ORDER BY sender",
                        &[&(sequence as i64)],
                    )
                    .unwrap();
                assert_eq!(rows.len(), n);
                for (i, row) in rows.iter().enumerate() {
                    let seen = row.get::<_, i64>(1) as u64;
                    if sequence == 1 {
                        observations.push(Observation {
                            node: row.get(0),
                            release: if i < needed { "0.2.0" } else { "0.1.0" }.into(),
                            boot_id: format!("boot{i}"),
                            last_seen: seen,
                            compatible_since: seen,
                            draining: false,
                            previous_writer_fenced: true,
                        });
                    } else {
                        observations[i].last_seen = seen;
                    }
                }
                if sequence == 1 {
                    std::thread::sleep(Duration::from_secs(6));
                }
            }
            let now = observations.iter().map(|o| o.last_seen).max().unwrap();
            assert!(next_generation(&policy, &m, &observations, now, false).is_err());
            let next = next_generation(&policy, &m, &observations, now, true)
                .unwrap()
                .unwrap();
            assert_eq!((next.epoch, next.active_generation), (2, 2));
            let minority = &observations[needed..];
            assert!(decide(&policy, &m, minority, now)
                .unwrap()
                .eligible_voters
                .is_empty());
            let attempts: Vec<_> = (0..n).map(|_| session(n)).collect();
            let wins = std::thread::scope(|s| {
                let attempts: Vec<_> = attempts
                    .into_iter()
                    .map(|mut c| {
                        s.spawn(move || {
                            let mut tx = c.transaction().unwrap();
                            require_sync(&mut tx, 2).unwrap();
                            let won = tx
                                .execute("UPDATE mb_peer_control SET epoch=2 WHERE epoch=1", &[])
                                .unwrap()
                                == 1;
                            if won {
                                assert_eq!(
                                    tx.execute(
                                        "UPDATE mb_peer_enrolled SET epoch=2 WHERE epoch=1",
                                        &[]
                                    )
                                    .unwrap(),
                                    n as u64
                                );
                            }
                            tx.commit().unwrap();
                            if won {
                                confirm_replay(&mut c, 2).unwrap();
                            }
                            won
                        })
                    })
                    .collect();
                attempts
                    .into_iter()
                    .filter_map(|h| h.join().unwrap().then_some(()))
                    .count()
            });
            assert_eq!(wins, 1);
            assert!(beat(n, 0, 1, 3).is_err());
            let active = decide(&policy, &next, &observations, now)
                .unwrap()
                .eligible_voters;
            assert_eq!(active.len(), needed);
            for i in 0..needed {
                beat(n, i, 2, 1).unwrap();
            }
            assert!(beat(n, 0, 2, 1).is_err());
            assert_eq!(
                db.query_one("SELECT count(*) FROM mb_peer_heartbeat WHERE epoch=2", &[])
                    .unwrap()
                    .get::<_, i64>(0),
                needed as i64
            );
            println!(
                "PASS {n} signed identities, one epoch CAS winner, stale epoch and replay refused"
            );
        }
    }
}
