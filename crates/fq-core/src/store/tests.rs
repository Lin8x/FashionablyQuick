//! Replica tests: storage, encryption at rest, and the sync scenarios: two devices offline,
//! delete versus edit, clock skew, duplicate delivery, restart mid-sync, and convergence under
//! arbitrary delivery order.

use super::*;
use crate::domain::Item;
use std::sync::atomic::{AtomicU64, Ordering};

const START: u64 = 1_800_000_000_000;

struct Dev {
    replica: Replica,
    dir: tempfile::TempDir,
    master: SecretKey,
    time: Arc<AtomicU64>,
}

impl Dev {
    fn time_source(t: &Arc<AtomicU64>) -> TimeSource {
        let t = t.clone();
        Arc::new(move || t.load(Ordering::SeqCst))
    }

    fn first(name: &str) -> Dev {
        let dir = tempfile::tempdir().unwrap();
        let master = SecretKey::generate().unwrap();
        let mut replica = Replica::create(dir.path(), &master, name).unwrap();
        let time = Arc::new(AtomicU64::new(START));
        replica.set_time_source(Self::time_source(&time));
        Dev {
            replica,
            dir,
            master,
            time,
        }
    }

    /// Pairs a new device with `inviter`.
    fn joined(inviter: &mut Dev, name: &str) -> Dev {
        let dir = tempfile::tempdir().unwrap();
        let master = SecretKey::generate().unwrap();
        let identity = DeviceIdentity::generate().unwrap();
        let invitation = inviter.replica.invite(&identity.public(), name).unwrap();
        let mut replica = Replica::join(
            dir.path(),
            &master,
            identity,
            &inviter.replica.public_identity(),
            &invitation,
        )
        .unwrap();
        let time = Arc::new(AtomicU64::new(inviter.time.load(Ordering::SeqCst)));
        replica.set_time_source(Self::time_source(&time));
        Dev {
            replica,
            dir,
            master,
            time,
        }
    }

    fn advance(&self, ms: u64) {
        self.time.fetch_add(ms, Ordering::SeqCst);
    }

    fn batch(&self) -> (String, Vec<u8>) {
        let ops = self.replica.local_ops().unwrap();
        (
            self.replica.device_id().to_owned(),
            self.replica.seal_batch(&ops).unwrap(),
        )
    }

    fn receive(&mut self, from: &Dev) -> Result<ReceiveReport, StoreError> {
        let (id, b) = from.batch();
        self.replica.receive_batch(&id, &b)
    }

    fn reopen(self) -> Dev {
        let Dev {
            replica,
            dir,
            master,
            time,
        } = self;
        drop(replica);
        let mut replica = Replica::open(dir.path(), &master).unwrap();
        replica.set_time_source(Dev::time_source(&time));
        Dev {
            replica,
            dir,
            master,
            time,
        }
    }
}

/// Everyone sends their own ops to everyone else (as through the relay).
fn sync_all(devs: &mut [&mut Dev]) {
    for _ in 0..2 {
        let batches: Vec<(String, Vec<u8>)> = devs.iter().map(|d| d.batch()).collect();
        for d in devs.iter_mut() {
            for (id, b) in &batches {
                if id != d.replica.device_id() {
                    let _ = d.replica.receive_batch(id, b);
                }
            }
        }
    }
}

fn shirt(name: &str) -> Item {
    let mut i = Item::new(name);
    i.category_id = Some("tops".into());
    i
}

fn snapshot(d: &Dev) -> (Vec<Item>, Vec<String>) {
    let mut items = d.replica.items().unwrap();
    items.sort_by(|a, b| a.id.cmp(&b.id));
    let mut conflicts: Vec<String> = d
        .replica
        .conflicts()
        .unwrap()
        .iter()
        .map(|c| format!("{c:?}"))
        .collect();
    conflicts.sort();
    (items, conflicts)
}

#[test]
fn items_persist_encrypted_and_need_the_master_key() {
    let mut a = Dev::first("laptop");
    let mut item = shirt("Blue shirt");
    a.replica.put_item(&mut item).unwrap();
    let a = a.reopen();
    assert_eq!(a.replica.items().unwrap(), vec![item.clone()]);
    assert!(
        Replica::open(a.dir.path(), &SecretKey::generate().unwrap()).is_err(),
        "wrong master key"
    );
    // Nothing readable in the database file.
    let raw = std::fs::read(a.dir.path().join(DB)).unwrap();
    let wal = std::fs::read(a.dir.path().join("closet.db-wal")).unwrap_or_default();
    for blob in [&raw, &wal] {
        assert!(
            !blob.windows(10).any(|w| w == b"Blue shirt"),
            "plaintext item name on disk"
        );
    }
}

#[test]
fn tampered_records_are_detected() {
    let mut a = Dev::first("laptop");
    a.replica.put_item(&mut shirt("Shirt")).unwrap();
    let mut data: Vec<u8> = a
        .replica
        .conn
        .query_row("SELECT data FROM records WHERE kind='item'", [], |r| {
            r.get(0)
        })
        .unwrap();
    data[40] ^= 1;
    a.replica
        .conn
        .execute("UPDATE records SET data=? WHERE kind='item'", [data])
        .unwrap();
    assert!(matches!(a.replica.items(), Err(StoreError::Crypto(_))));
}

#[test]
fn unchanged_saves_write_nothing() {
    let mut a = Dev::first("laptop");
    let mut item = shirt("Shirt");
    assert!(a.replica.put_item(&mut item).unwrap().is_some());
    assert!(a.replica.put_item(&mut item).unwrap().is_none());
    item.brand = "Acme".into();
    assert!(a.replica.put_item(&mut item).unwrap().is_some());
    assert_eq!(
        a.replica
            .local_ops()
            .unwrap()
            .iter()
            .filter(|o| o.kind == "item")
            .count(),
        2
    );
}

#[test]
fn invalid_items_are_refused() {
    let mut a = Dev::first("laptop");
    let mut bad = shirt("  ");
    assert!(matches!(
        a.replica.put_item(&mut bad),
        Err(StoreError::Invalid(_))
    ));
}

#[test]
fn pairing_needs_the_right_inviter() {
    let mut a = Dev::first("laptop");
    let identity = DeviceIdentity::generate().unwrap();
    let invitation = a.replica.invite(&identity.public(), "phone").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let impostor = DeviceIdentity::generate().unwrap().public();
    assert!(
        Replica::join(
            dir.path(),
            &SecretKey::generate().unwrap(),
            identity.clone(),
            &impostor,
            &invitation
        )
        .is_err()
    );
    let other = DeviceIdentity::generate().unwrap();
    let dir2 = tempfile::tempdir().unwrap();
    assert!(
        Replica::join(
            dir2.path(),
            &SecretKey::generate().unwrap(),
            other,
            &a.replica.public_identity(),
            &invitation
        )
        .is_err(),
        "an invitation is sealed to one device"
    );
}

#[test]
fn a_new_device_gets_the_whole_closet() {
    let mut a = Dev::first("laptop");
    let mut item = shirt("Shirt");
    a.replica.put_item(&mut item).unwrap();
    let mut b = Dev::joined(&mut a, "phone");
    b.receive(&a).unwrap();
    assert_eq!(b.replica.items().unwrap(), vec![item]);
    let names: Vec<String> = b
        .replica
        .devices()
        .unwrap()
        .into_iter()
        .map(|d| d.name)
        .collect();
    assert!(
        names.contains(&"laptop".to_string()) && names.contains(&"phone".to_string()),
        "{names:?}"
    );
}

#[test]
fn two_devices_offline_editing_different_fields_merge() {
    let mut a = Dev::first("laptop");
    let mut item = shirt("Shirt");
    a.replica.put_item(&mut item).unwrap();
    let mut b = Dev::joined(&mut a, "phone");
    b.receive(&a).unwrap();
    // Both offline.
    let mut on_a = item.clone();
    on_a.brand = "Acme".into();
    a.advance(1000);
    a.replica.put_item(&mut on_a).unwrap();
    let mut on_b = item.clone();
    on_b.size = "M".into();
    b.advance(2000);
    b.replica.put_item(&mut on_b).unwrap();
    sync_all(&mut [&mut a, &mut b]);
    for d in [&a, &b] {
        let got = d.replica.item(&item.id).unwrap().unwrap();
        assert_eq!((got.brand.as_str(), got.size.as_str()), ("Acme", "M"));
        assert!(d.replica.conflicts().unwrap().is_empty());
    }
}

#[test]
fn concurrent_edits_to_one_field_pick_the_same_winner_and_list_a_conflict() {
    let mut a = Dev::first("laptop");
    let mut item = shirt("Shirt");
    a.replica.put_item(&mut item).unwrap();
    let mut b = Dev::joined(&mut a, "phone");
    b.receive(&a).unwrap();
    let mut on_a = item.clone();
    on_a.name = "Navy shirt".into();
    a.advance(1000);
    a.replica.put_item(&mut on_a).unwrap();
    let mut on_b = item.clone();
    on_b.name = "Blue shirt".into();
    b.advance(5000); // later
    b.replica.put_item(&mut on_b).unwrap();
    sync_all(&mut [&mut a, &mut b]);
    assert_eq!(snapshot(&a), snapshot(&b));
    let got = a.replica.item(&item.id).unwrap().unwrap();
    assert_eq!(got.name, "Blue shirt", "later write wins");
    let conflicts = a.replica.conflicts().unwrap();
    assert_eq!(conflicts.len(), 1);
    assert!(
        matches!(&conflicts[0], Conflict::Field { field, other, .. } if field == "name" && other == "Navy shirt")
    );
    // Resolve on A by choosing the other value; both devices settle.
    a.advance(10_000);
    a.replica
        .set_field("item", &item.id, "name", "Navy shirt".into())
        .unwrap();
    sync_all(&mut [&mut a, &mut b]);
    for d in [&a, &b] {
        assert_eq!(
            d.replica.item(&item.id).unwrap().unwrap().name,
            "Navy shirt"
        );
        assert!(d.replica.conflicts().unwrap().is_empty());
    }
    assert_eq!(snapshot(&a), snapshot(&b));
}

#[test]
fn keeping_the_current_value_also_resolves() {
    let mut a = Dev::first("laptop");
    let mut item = shirt("Shirt");
    a.replica.put_item(&mut item).unwrap();
    let mut b = Dev::joined(&mut a, "phone");
    b.receive(&a).unwrap();
    item.notes = "from a".into();
    a.advance(1);
    a.replica.put_item(&mut item.clone()).unwrap();
    let mut on_b = a.replica.item(&item.id).unwrap().unwrap();
    on_b.notes = "from b".into();
    b.advance(2);
    b.replica.put_item(&mut on_b).unwrap();
    sync_all(&mut [&mut a, &mut b]);
    assert_eq!(a.replica.conflicts().unwrap().len(), 1);
    b.advance(100);
    b.replica
        .set_field("item", &item.id, "notes", "from b".into())
        .unwrap();
    sync_all(&mut [&mut a, &mut b]);
    assert!(a.replica.conflicts().unwrap().is_empty() && b.replica.conflicts().unwrap().is_empty());
}

#[test]
fn delete_versus_edit() {
    let mut a = Dev::first("laptop");
    let mut item = shirt("Shirt");
    a.replica.put_item(&mut item).unwrap();
    let mut b = Dev::joined(&mut a, "phone");
    b.receive(&a).unwrap();
    // A deletes; B, offline, edits afterwards.
    a.advance(1000);
    a.replica.delete("item", &item.id).unwrap();
    let mut on_b = item.clone();
    on_b.notes = "needs a button".into();
    b.advance(3000);
    b.replica.put_item(&mut on_b).unwrap();
    sync_all(&mut [&mut a, &mut b]);
    assert_eq!(snapshot(&a), snapshot(&b));
    for d in [&a, &b] {
        assert!(
            d.replica.item(&item.id).unwrap().is_none(),
            "the delete stands until someone chooses"
        );
        assert!(matches!(
            d.replica.conflicts().unwrap().as_slice(),
            [Conflict::EditedAfterDelete { .. }]
        ));
    }
    // B restores: the item comes back with B's edit, everywhere.
    b.advance(1000);
    b.replica.restore("item", &item.id).unwrap();
    sync_all(&mut [&mut a, &mut b]);
    for d in [&a, &b] {
        assert_eq!(
            d.replica.item(&item.id).unwrap().unwrap().notes,
            "needs a button"
        );
        assert!(d.replica.conflicts().unwrap().is_empty());
    }
}

#[test]
fn an_edit_older_than_the_delete_is_simply_gone() {
    let mut a = Dev::first("laptop");
    let mut item = shirt("Shirt");
    a.replica.put_item(&mut item).unwrap();
    let mut b = Dev::joined(&mut a, "phone");
    b.receive(&a).unwrap();
    let mut on_b = item.clone();
    on_b.notes = "old edit".into();
    b.advance(1000);
    b.replica.put_item(&mut on_b).unwrap();
    a.advance(5000);
    a.replica.delete("item", &item.id).unwrap();
    sync_all(&mut [&mut a, &mut b]);
    for d in [&a, &b] {
        assert!(d.replica.item(&item.id).unwrap().is_none());
        assert!(d.replica.conflicts().unwrap().is_empty());
    }
    // Deleting again also clears an edited-after-delete conflict ("keep deleted").
    assert_eq!(
        a.replica.deleted_ids("item").unwrap(),
        vec![item.id.clone()]
    );
}

#[test]
fn clock_skew_is_held_back_until_time_catches_up() {
    let mut a = Dev::first("laptop");
    let mut b = Dev::joined(&mut a, "phone");
    b.receive(&a).unwrap();
    a.receive(&b).unwrap();
    b.advance(2 * 60 * 60 * 1000); // B's clock runs two hours fast
    let mut item = shirt("From the future");
    b.replica.put_item(&mut item).unwrap();
    let report = a.receive(&b).unwrap();
    assert!(report.quarantined > 0);
    assert!(a.replica.item(&item.id).unwrap().is_none());
    assert_eq!(a.replica.held().unwrap()[0].0, "clock-skew");
    // A's own new edits still sort after everything it has seen.
    a.advance(60 * 60 * 1000);
    assert_eq!(
        a.replica.retry_held().unwrap(),
        0,
        "still more than ten minutes ahead"
    );
    a.advance(60 * 60 * 1000);
    assert!(a.replica.retry_held().unwrap() > 0);
    assert_eq!(
        a.replica.item(&item.id).unwrap().unwrap().name,
        "From the future"
    );
    assert!(a.replica.held().unwrap().is_empty());
}

#[test]
fn a_slow_clock_still_orders_edits_after_what_it_has_seen() {
    let mut a = Dev::first("laptop");
    let mut b = Dev::joined(&mut a, "phone");
    b.receive(&a).unwrap();
    a.advance(5 * 60 * 1000); // A is five minutes ahead (within tolerance)
    let mut item = shirt("Shirt");
    a.replica.put_item(&mut item).unwrap();
    b.receive(&a).unwrap();
    let mut edit = item.clone();
    edit.name = "Renamed on the slow device".into();
    b.replica.put_item(&mut edit).unwrap();
    a.receive(&b).unwrap();
    assert_eq!(
        a.replica.item(&item.id).unwrap().unwrap().name,
        "Renamed on the slow device"
    );
    assert!(a.replica.conflicts().unwrap().is_empty());
}

#[test]
fn duplicate_delivery_is_ignored() {
    let mut a = Dev::first("laptop");
    let mut b = Dev::joined(&mut a, "phone");
    a.replica.put_item(&mut shirt("Shirt")).unwrap();
    let first = b.receive(&a).unwrap();
    let again = b.receive(&a).unwrap();
    assert!(first.applied > 0);
    assert_eq!(again.applied, 0);
    assert_eq!(again.duplicates, first.applied);
    assert_eq!(b.replica.items().unwrap().len(), 1);
}

#[test]
fn restart_mid_sync_leaves_no_partial_state() {
    let mut a = Dev::first("laptop");
    let mut b = Dev::joined(&mut a, "phone");
    for n in 0..5 {
        a.replica
            .put_item(&mut shirt(&format!("Shirt {n}")))
            .unwrap();
    }
    let (id, bytes) = a.batch();
    assert!(b.replica.receive_batch_crashing(&id, &bytes, 3).is_err());
    let mut b = b.reopen();
    assert!(
        b.replica.items().unwrap().is_empty(),
        "the interrupted batch was rolled back"
    );
    let report = b.replica.receive_batch(&id, &bytes).unwrap();
    assert_eq!(report.duplicates, 0);
    assert_eq!(b.replica.items().unwrap().len(), 5);
    // The clock survives a restart too: new ops sort after received ones.
    let mut b = b.reopen();
    let mut mine = shirt("Mine");
    b.replica.put_item(&mut mine).unwrap();
    let newest = b.replica.local_ops().unwrap().last().unwrap().hlc.clone();
    assert!(
        a.replica
            .local_ops()
            .unwrap()
            .iter()
            .all(|o| o.hlc < newest)
    );
}

#[test]
fn a_device_introduced_elsewhere_is_accepted_once_known() {
    let mut a = Dev::first("laptop");
    let mut b = Dev::joined(&mut a, "phone");
    b.receive(&a).unwrap();
    let mut c = Dev::joined(&mut a, "tablet");
    c.receive(&a).unwrap();
    c.replica.put_item(&mut shirt("From the tablet")).unwrap();
    // B hears from C before hearing (from A) that C exists: held, not lost.
    assert!(matches!(b.receive(&c), Err(StoreError::UnknownDevice(_))));
    assert!(b.replica.items().unwrap().is_empty());
    b.receive(&a).unwrap();
    assert_eq!(
        b.replica.items().unwrap().len(),
        1,
        "held batch applied after C became known"
    );
}

#[test]
fn removed_devices_are_refused() {
    let mut a = Dev::first("laptop");
    let mut b = Dev::joined(&mut a, "phone");
    b.receive(&a).unwrap();
    a.replica.revoke_device(b.replica.device_id()).unwrap();
    b.replica.put_item(&mut shirt("After removal")).unwrap();
    assert!(matches!(a.receive(&b), Err(StoreError::UnknownDevice(_))));
    assert!(a.replica.items().unwrap().is_empty());
    let own = a.replica.device_id().to_string();
    assert!(a.replica.revoke_device(&own).is_err());
}

#[test]
fn batches_from_another_closet_are_refused() {
    let mut a = Dev::first("laptop");
    let mut b = Dev::joined(&mut a, "phone");
    let stranger = Dev::first("stranger");
    let (_, bytes) = stranger.batch();
    // Even claiming to be A, a stranger's batch fails the signature check.
    assert!(
        b.replica
            .receive_batch(a.replica.device_id(), &bytes)
            .is_err()
    );
}

/// Three devices make random edits and deletes, syncing in a random order with repeats and
/// partial deliveries. At the end, every device has the same closet and the same conflicts.
#[test]
fn three_devices_converge_under_any_delivery_order() {
    for seed in 1..=6u64 {
        let mut rng = seed;
        let mut next = move |n: u64| {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (rng >> 33) % n
        };
        let mut a = Dev::first("a");
        let mut b = Dev::joined(&mut a, "b");
        let mut c = Dev::joined(&mut a, "c");
        sync_all(&mut [&mut a, &mut b, &mut c]);
        let mut ids = Vec::new();
        for n in 0..4 {
            let mut i = shirt(&format!("Shirt {n}"));
            a.replica.put_item(&mut i).unwrap();
            ids.push(i.id.clone());
        }
        sync_all(&mut [&mut a, &mut b, &mut c]);
        for _ in 0..60 {
            let who = next(3);
            let dev: &mut Dev = match who {
                0 => &mut a,
                1 => &mut b,
                _ => &mut c,
            };
            dev.advance(1 + next(3000));
            let id = &ids[next(ids.len() as u64) as usize];
            match next(10) {
                0 => {
                    let _ = dev.replica.delete("item", id);
                }
                1 => {
                    let _ = dev.replica.restore("item", id);
                }
                _ => {
                    if let Ok(Some(mut item)) = dev.replica.item(id) {
                        match next(3) {
                            0 => item.name = format!("name {}", next(5)),
                            1 => item.brand = format!("brand {}", next(5)),
                            _ => item.notes = format!("note {}", next(5)),
                        }
                        dev.replica.put_item(&mut item).unwrap();
                    }
                }
            }
            // Occasionally deliver one device's ops to another.
            if next(3) == 0 {
                let (from, to) = (next(3), next(3));
                if from != to {
                    let (sender, bytes) = [&a, &b, &c][from as usize].batch();
                    let target: &mut Dev = match to {
                        0 => &mut a,
                        1 => &mut b,
                        _ => &mut c,
                    };
                    let _ = target.replica.receive_batch(&sender, &bytes);
                }
            }
        }
        sync_all(&mut [&mut a, &mut b, &mut c]);
        let sa = snapshot(&a);
        assert_eq!(sa, snapshot(&b), "seed {seed}: a and b differ");
        assert_eq!(sa, snapshot(&c), "seed {seed}: a and c differ");
    }
}

#[test]
fn photos_are_encrypted_and_checked() {
    let mut a = Dev::first("laptop");
    let png = [b"\x89PNG\r\n\x1a\n".to_vec(), vec![7u8; 4000]].concat();
    let id = a.replica.put_photo("item-1", "original", &png).unwrap();
    assert_eq!(a.replica.photo(&id).unwrap(), png);
    assert_eq!(
        a.replica.photos_of("item-1").unwrap(),
        vec![(id.clone(), "original".to_string())]
    );
    let path = a.dir.path().join("media").join(format!("{id}.fqp"));
    let mut raw = std::fs::read(&path).unwrap();
    assert!(
        !raw.windows(4).any(|w| w == b"\x89PNG"),
        "photo stored in the clear"
    );
    let n = raw.len() - 5;
    raw[n] ^= 1;
    std::fs::write(&path, &raw).unwrap();
    assert!(a.replica.photo(&id).is_err());
    assert!(matches!(
        a.replica.photo("missing"),
        Err(StoreError::NotFound)
    ));
}

#[test]
fn profile_preferences_outfits_and_wear() {
    let mut a = Dev::first("laptop");
    let mut item = shirt("Shirt");
    a.replica.put_item(&mut item).unwrap();
    let mut outfit = crate::domain::Outfit {
        id: crate::domain::new_id(),
        name: "Office".into(),
        item_ids: vec![item.id.clone()],
        occasion: String::new(),
        notes: String::new(),
        missing_items: vec![],
    };
    a.replica.put_outfit(&mut outfit).unwrap();
    let mut profile = crate::domain::Profile::default();
    profile.measurements.insert("waist".into(), 80.0);
    a.replica.put_profile(&profile).unwrap();
    let prefs = crate::domain::generate::GenerationRequest {
        cohesion: 75,
        ..Default::default()
    };
    a.replica.put_preferences(&prefs).unwrap();
    let wear = crate::domain::WearEvent {
        id: crate::domain::new_id(),
        date: "2026-12-03".into(),
        items: vec![crate::domain::WornItem {
            id: item.id.clone(),
            name: item.name.clone(),
        }],
    };
    a.replica.put_wear(&wear).unwrap();
    let a = a.reopen();
    assert_eq!(a.replica.outfits().unwrap(), vec![outfit]);
    assert_eq!(a.replica.profile().unwrap(), profile);
    assert_eq!(a.replica.preferences().unwrap().cohesion, 75);
    assert_eq!(a.replica.wear_events().unwrap(), vec![wear]);
}
