use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
/// Discriminants are indexes into `Prayer::ALL` and `Settings::lead_minutes`.
pub enum Prayer {
    Subuh = 0,
    Dzuhur = 1,
    Ashar = 2,
    Maghrib = 3,
    Isya = 4,
}

impl Prayer {
    pub const ALL: [Prayer; 5] = [
        Prayer::Subuh,
        Prayer::Dzuhur,
        Prayer::Ashar,
        Prayer::Maghrib,
        Prayer::Isya,
    ];
}

/// Free-standing alias so callers may write `model::ALL`.
pub const ALL: [Prayer; 5] = Prayer::ALL;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    MyQuran,
    Aladhan,
    Offline,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DaySchedule {
    pub date: NaiveDate,
    pub tz: Tz,
    pub subuh: DateTime<Utc>,
    pub terbit: DateTime<Utc>,
    pub dzuhur: DateTime<Utc>,
    pub ashar: DateTime<Utc>,
    pub maghrib: DateTime<Utc>,
    pub isya: DateTime<Utc>,
    pub source: Source,
}

impl DaySchedule {
    pub fn time(&self, p: Prayer) -> DateTime<Utc> {
        match p {
            Prayer::Subuh => self.subuh,
            Prayer::Dzuhur => self.dzuhur,
            Prayer::Ashar => self.ashar,
            Prayer::Maghrib => self.maghrib,
            Prayer::Isya => self.isya,
        }
    }
}
