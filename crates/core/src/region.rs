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
    /// Timezone at the centroid: myquran times are local to the kabupaten/kota, which can
    /// differ from the GPS timezone near a WIB/WITA/WIT border (R15).
    pub tz: Tz,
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
fn parse_kabkota(csv: &str, tz_finder: &tzf_rs::DefaultFinder) -> Vec<KabKota> {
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
            let lat: f64 = f[3].parse().unwrap_or_else(|_| bad());
            let lon: f64 = f[4].parse().unwrap_or_else(|_| bad());
            KabKota {
                id: f[0].clone(),
                lokasi: f[1].clone(),
                lat,
                lon,
                tz: tz_at(tz_finder, lat, lon),
            }
        })
        .collect()
}

fn tz_at(finder: &tzf_rs::DefaultFinder, lat: f64, lon: f64) -> Tz {
    finder
        .get_tz_name(lon, lat)
        .parse::<Tz>()
        .unwrap_or(Tz::UTC)
}

impl RegionResolver {
    pub fn new() -> RegionResolver {
        let tz_finder = tzf_rs::DefaultFinder::new();
        RegionResolver {
            boundaries: CountryBoundaries::from_reader(BOUNDARIES_ODBL_360X180)
                .expect("embedded country boundaries are valid"),
            kabkota: parse_kabkota(KABKOTA_CSV, &tz_finder),
            tz_finder,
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
        let tz = tz_at(&self.tz_finder, lat, lon);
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

impl RegionResolver {
    /// Indonesian kab/kota whose name contains `query` (any case); names starting with it
    /// (ignoring "KOTA " / "KAB. ") first, then by name; at most `limit`. Empty query: none.
    pub fn search(&self, query: &str, limit: usize) -> Vec<KabKota> {
        let q = query.trim().to_uppercase();
        if q.is_empty() {
            return Vec::new();
        }
        let bare = |k: &KabKota| -> String {
            let l = k.lokasi.as_str();
            l.strip_prefix("KOTA ")
                .or_else(|| l.strip_prefix("KAB. "))
                .unwrap_or(l)
                .to_string()
        };
        let mut hits: Vec<(bool, String, &KabKota)> = self
            .kabkota
            .iter()
            .filter(|k| k.lokasi.contains(&q))
            .map(|k| (!bare(k).starts_with(&q), bare(k), k))
            .collect();
        hits.sort_by(|a, b| (a.0, &a.1, &a.2.lokasi).cmp(&(b.0, &b.1, &b.2.lokasi)));
        hits.into_iter().take(limit).map(|h| h.2.clone()).collect()
    }

    pub fn by_id(&self, id: &str) -> Option<KabKota> {
        self.kabkota.iter().find(|k| k.id == id).cloned()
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
        let all = parse_kabkota(KABKOTA_CSV, &resolver().tz_finder);
        assert_eq!(all.len(), 517);
        assert!(all.iter().all(|k| k.tz.name().starts_with("Asia/")));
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

    #[test]
    fn kabkota_carries_its_own_tz() {
        // GPS in Java (WIB) but nearest centroid is Jembrana, Bali (WITA).
        let r = resolver().resolve(-8.14, 114.40);
        assert_eq!(r.tz, chrono_tz::Asia::Jakarta);
        let k = r.kabkota.unwrap();
        assert_eq!(k.id, "1705");
        assert_eq!(k.tz, chrono_tz::Asia::Makassar);
    }
}
