use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::model::Prayer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PrayerKey {
    pub date: NaiveDate,
    pub prayer: Prayer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    TepatWaktu,
    Jamak,
    Uzur,
    Terlewat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProofKind {
    Photo,
    Button,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnlockEvent {
    pub key: PrayerKey,
    pub device_id: String,
    pub kind: ProofKind,
    pub jamak: bool,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// Index = order of `Prayer::ALL`.
    pub lead_minutes: [u32; 5],
    pub uzur: bool,
    /// Absent in settings stored before languages existed.
    #[serde(default)]
    pub language: Language,
    pub updated_at: DateTime<Utc>,
}

/// UI language choice; `System` follows the device language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    System,
    Indonesian,
    English,
}

/// Best status wins: `TepatWaktu > Jamak > Uzur > Terlewat`.
pub fn merge_status(a: Status, b: Status) -> Status {
    fn rank(s: Status) -> u8 {
        match s {
            Status::TepatWaktu => 3,
            Status::Jamak => 2,
            Status::Uzur => 1,
            Status::Terlewat => 0,
        }
    }
    if rank(a) >= rank(b) { a } else { b }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceKind {
    Primary,
    Linked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceIdentity {
    pub id: String,
    pub kind: DeviceKind,
}

/// Prayer whose jamak event also covers `p` (same date): Ashar<-Dzuhur, Isya<-Maghrib.
fn jamak_source(p: Prayer) -> Option<Prayer> {
    match p {
        Prayer::Ashar => Some(Prayer::Dzuhur),
        Prayer::Isya => Some(Prayer::Maghrib),
        _ => None,
    }
}

fn covered_by_jamak(key: PrayerKey, events: &[UnlockEvent]) -> impl Iterator<Item = &UnlockEvent> {
    let src = jamak_source(key.prayer);
    events
        .iter()
        .filter(move |e| e.jamak && Some(e.key.prayer) == src && e.key.date == key.date)
}

/// Photo (any device) unlocks everywhere; any other event only unlocks its own device.
pub fn is_unlocked(key: PrayerKey, events: &[UnlockEvent], device: &DeviceIdentity) -> bool {
    let opens = |e: &UnlockEvent| e.kind == ProofKind::Photo || e.device_id == device.id;
    events.iter().any(|e| e.key == key && opens(e)) || covered_by_jamak(key, events).any(opens)
}

/// When `key` was proven: its earliest own event, else the earliest jamak event covering it.
pub fn proof_time(key: PrayerKey, events: &[UnlockEvent]) -> Option<DateTime<Utc>> {
    let own = events.iter().filter(|e| e.key == key).map(|e| e.at).min();
    own.or_else(|| covered_by_jamak(key, events).map(|e| e.at).min())
}

pub fn final_status(key: PrayerKey, events: &[UnlockEvent], uzur: bool) -> Status {
    if events.iter().any(|e| e.key == key) {
        Status::TepatWaktu
    } else if covered_by_jamak(key, events).next().is_some() {
        Status::Jamak
    } else if uzur {
        Status::Uzur
    } else {
        Status::Terlewat
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_status_order() {
        use Status::*;
        let order = [TepatWaktu, Jamak, Uzur, Terlewat];
        for (i, a) in order.iter().enumerate() {
            for (j, b) in order.iter().enumerate() {
                assert_eq!(merge_status(*a, *b), order[i.min(j)]);
            }
        }
    }

    fn ev(date: u32, prayer: Prayer, dev: &str, kind: ProofKind, jamak: bool) -> UnlockEvent {
        UnlockEvent {
            key: key(date, prayer),
            device_id: dev.into(),
            kind,
            jamak,
            at: DateTime::<Utc>::UNIX_EPOCH,
        }
    }
    fn key(day: u32, prayer: Prayer) -> PrayerKey {
        PrayerKey {
            date: NaiveDate::from_ymd_opt(2026, 12, day).unwrap(),
            prayer,
        }
    }
    fn dev(id: &str, kind: DeviceKind) -> DeviceIdentity {
        DeviceIdentity {
            id: id.into(),
            kind,
        }
    }

    #[test]
    fn photo_unlocks_every_device() {
        let e = [ev(1, Prayer::Subuh, "phone", ProofKind::Photo, false)];
        let k = key(1, Prayer::Subuh);
        assert!(is_unlocked(k, &e, &dev("laptop", DeviceKind::Linked)));
    }

    #[test]
    fn button_unlocks_only_its_device() {
        let e = [ev(1, Prayer::Subuh, "laptop", ProofKind::Button, false)];
        let k = key(1, Prayer::Subuh);
        assert!(!is_unlocked(k, &e, &dev("phone", DeviceKind::Primary)));
        assert!(is_unlocked(k, &e, &dev("laptop", DeviceKind::Linked)));
    }

    #[test]
    fn jamak_dzuhur_covers_ashar_same_date() {
        let e = [ev(1, Prayer::Dzuhur, "phone", ProofKind::Photo, true)];
        let d = dev("laptop", DeviceKind::Linked);
        assert!(is_unlocked(key(1, Prayer::Ashar), &e, &d));
        assert!(!is_unlocked(key(2, Prayer::Ashar), &e, &d));
        assert_eq!(
            final_status(key(1, Prayer::Ashar), &e, false),
            Status::Jamak
        );
    }

    #[test]
    fn jamak_from_ashar_covers_nothing() {
        let e = [ev(1, Prayer::Ashar, "phone", ProofKind::Photo, true)];
        let d = dev("phone", DeviceKind::Primary);
        assert!(!is_unlocked(key(1, Prayer::Maghrib), &e, &d));
    }

    #[test]
    fn proof_time_own_then_jamak() {
        let d = ev(1, Prayer::Dzuhur, "a", ProofKind::Photo, true);
        let ashar = key(1, Prayer::Ashar);
        assert_eq!(
            proof_time(key(1, Prayer::Dzuhur), std::slice::from_ref(&d)),
            Some(d.at)
        );
        assert_eq!(proof_time(ashar, std::slice::from_ref(&d)), Some(d.at));
        assert_eq!(proof_time(key(1, Prayer::Isya), &[d]), None);
    }

    #[test]
    fn final_statuses() {
        let k = key(1, Prayer::Subuh);
        assert_eq!(final_status(k, &[], true), Status::Uzur);
        assert_eq!(final_status(k, &[], false), Status::Terlewat);
        let e = [ev(1, Prayer::Subuh, "laptop", ProofKind::Button, false)];
        assert_eq!(final_status(k, &e, false), Status::TepatWaktu);
    }

    #[test]
    fn merge_order() {
        assert_eq!(
            merge_status(Status::Terlewat, Status::TepatWaktu),
            Status::TepatWaktu
        );
        assert_eq!(merge_status(Status::Uzur, Status::Jamak), Status::Jamak);
    }

    #[test]
    fn button_jamak_unlocks_partner_only_on_its_device() {
        let e = [ev(1, Prayer::Dzuhur, "laptop", ProofKind::Button, true)];
        let k = key(1, Prayer::Ashar);
        assert!(!is_unlocked(k, &e, &dev("phone", DeviceKind::Primary)));
        assert!(is_unlocked(k, &e, &dev("laptop", DeviceKind::Linked)));
    }

    #[test]
    fn maghrib_jamak_covers_isya() {
        let e = [ev(1, Prayer::Maghrib, "phone", ProofKind::Photo, true)];
        let k = key(1, Prayer::Isya);
        assert!(is_unlocked(k, &e, &dev("phone", DeviceKind::Primary)));
        assert_eq!(final_status(k, &e, false), Status::Jamak);
    }

    #[test]
    fn jamak_status_from_another_devices_button() {
        let e = [ev(1, Prayer::Dzuhur, "laptop", ProofKind::Button, true)];
        assert_eq!(
            final_status(key(1, Prayer::Ashar), &e, false),
            Status::Jamak
        );
    }

    #[test]
    fn direct_event_beats_jamak_and_uzur() {
        let e = [
            ev(1, Prayer::Dzuhur, "phone", ProofKind::Photo, true),
            ev(1, Prayer::Ashar, "laptop", ProofKind::Button, false),
        ];
        assert_eq!(
            final_status(key(1, Prayer::Ashar), &e, true),
            Status::TepatWaktu
        );
    }
}
