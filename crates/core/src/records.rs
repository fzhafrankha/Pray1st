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
    pub updated_at: DateTime<Utc>,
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
}
