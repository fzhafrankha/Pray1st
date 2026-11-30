//! Offline resolver: coordinates -> country, IANA timezone, nearest Indonesian kabupaten/kota.

use chrono_tz::Tz;
use country_boundaries::{BOUNDARIES_ODBL_360X180, CountryBoundaries, LatLon};

const KABKOTA_CSV: &str = include_str!("../data/kabkota.csv");
const EARTH_RADIUS_KM: f64 = 6371.0;
const UNKNOWN_COUNTRY: &str = "XX";
const INDONESIA: &str = "ID";

#[derive(Debug, Clone, PartialEq)]
pub struct KabKota {
    pub id: String,
    pub lokasi: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub country: String,
    pub tz: Tz,
    pub kabkota: Option<KabKota>,
    pub lat: f64,
    pub lon: f64,
}

impl Region {
    pub fn key(&self) -> String {
        match &self.kabkota {
            Some(k) => format!("ID:{}", k.id),
            None => format!("{}:{:.1},{:.1}", self.country, self.lat, self.lon),
        }
    }
}

/// Expensive to construct (loads boundary + timezone data): create once and share (held by `Engine`).
pub struct RegionResolver {
    boundaries: CountryBoundaries,
    tz_finder: tzf_rs::DefaultFinder,
    kabkota: Vec<KabKota>,
}

/// Haversine distance in km between two (lat, lon) points in degrees.
pub fn distance_km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (lat1, lon1) = (a.0.to_radians(), a.1.to_radians());
    let (lat2, lon2) = (b.0.to_radians(), b.1.to_radians());
    let h = ((lat2 - lat1) / 2.0).sin().powi(2)
        + lat1.cos() * lat2.cos() * ((lon2 - lon1) / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_KM * h.sqrt().asin()
}

/// Split one CSV line; fields containing commas are double-quoted.
fn split_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => fields.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    fields.push(cur);
    fields
}

/// Panics on a malformed embedded row (programming error).
fn parse_kabkota(csv: &str) -> Vec<KabKota> {
    csv.lines()
        .enumerate()
        .skip(1)
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(n, line)| {
            let f = split_csv_line(line);
            let bad = || panic!("kabkota.csv: malformed row {}: {line}", n + 1);
            if f.len() != 5 {
                bad();
            }
            KabKota {
                id: f[0].clone(),
                lokasi: f[1].clone(),
                lat: f[3].parse().unwrap_or_else(|_| bad()),
                lon: f[4].parse().unwrap_or_else(|_| bad()),
            }
        })
        .collect()
}

impl RegionResolver {
    pub fn new() -> RegionResolver {
        RegionResolver {
            boundaries: CountryBoundaries::from_reader(BOUNDARIES_ODBL_360X180)
                .expect("embedded country boundaries are valid"),
            tz_finder: tzf_rs::DefaultFinder::new(),
            kabkota: parse_kabkota(KABKOTA_CSV),
        }
    }

    pub fn resolve(&self, lat: f64, lon: f64) -> Region {
        let country = LatLon::new(lat, lon)
            .ok()
            .and_then(|p| {
                self.boundaries
                    .ids(p)
                    .into_iter()
                    .find(|id| id.len() == 2)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| UNKNOWN_COUNTRY.to_string());
        let tz = self
            .tz_finder
            .get_tz_name(lon, lat)
            .parse::<Tz>()
            .unwrap_or(Tz::UTC);
        let kabkota = if country == INDONESIA {
            self.kabkota
                .iter()
                .min_by(|a, b| {
                    distance_km((lat, lon), (a.lat, a.lon))
                        .total_cmp(&distance_km((lat, lon), (b.lat, b.lon)))
                })
                .cloned()
        } else {
            None
        };
        Region {
            country,
            tz,
            kabkota,
            lat,
            lon,
        }
    }
}

impl Default for RegionResolver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;

    fn resolver() -> &'static RegionResolver {
        static R: OnceLock<RegionResolver> = OnceLock::new();
        R.get_or_init(RegionResolver::new)
    }

    #[test]
    fn embedded_csv_parses_fully() {
        assert_eq!(parse_kabkota(KABKOTA_CSV).len(), 517);
    }

    #[test]
    fn jakarta() {
        let r = resolver().resolve(-6.2088, 106.8456);
        assert_eq!(r.country, "ID");
        assert_eq!(r.tz, chrono_tz::Asia::Jakarta);
        assert_eq!(r.key(), "ID:1301");
    }

    #[test]
    fn bandung_city() {
        assert_eq!(
            resolver().resolve(-6.9175, 107.6191).kabkota.unwrap().id,
            "1219"
        );
    }

    #[test]
    fn jayapura_wit() {
        assert_eq!(
            resolver().resolve(-2.5337, 140.7181).tz,
            chrono_tz::Asia::Jayapura
        );
    }

    #[test]
    fn makkah() {
        let r = resolver().resolve(21.4225, 39.8262);
        assert_eq!(r.country, "SA");
        assert_eq!(r.tz, chrono_tz::Asia::Riyadh);
        assert!(r.kabkota.is_none());
        assert_eq!(r.key(), "SA:21.4,39.8");
    }

    #[test]
    fn ocean_falls_back() {
        assert_eq!(resolver().resolve(0.0, -140.0).country, "XX");
    }

    #[test]
    fn haversine_sanity() {
        let d = distance_km((0.0, 0.0), (0.0, 1.0));
        assert!((d - 111.19).abs() < 0.1);
    }
}
