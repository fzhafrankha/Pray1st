//! Generates crates/core/data/kabkota.csv (myquran ids + Nominatim centroids).
//!
//! MANUAL OVERRIDES in the committed CSV, re-apply them after every re-run:
//! - 1606 KAB. GRESIK: -7.1600,112.6500 (Nominatim hit Bawean island at -5.79)
//! - 2608 KAB. KEPULAUAN SELAYAR: -6.1200,120.4500 (Benteng, the regency seat)
//! - 3212 KOTA SOFIFI: row removed (duplicate of 3211; myquran has no schedule for 3212)
//! - 0207 KAB. LABUHANBATU: 2.1000000,99.8333000 (hand-entered coordinates)
mod normalize;

use serde::Deserialize;
use std::{thread::sleep, time::Duration};

const UA: &str = "PrayerReminder-datagen/0.1";
const MYQURAN: &str = "https://api.myquran.com/v2/sholat";
const NOMINATIM: &str = "https://nominatim.openstreetmap.org/search";
const NOMINATIM_GAP: Duration = Duration::from_millis(1100); // usage policy: >=1 req/s
const MYQURAN_GAP: Duration = Duration::from_millis(250);

#[derive(Deserialize)]
struct Kota {
    id: String,
    lokasi: String,
}
#[derive(Deserialize)]
struct Semua {
    data: Vec<Kota>,
}
#[derive(Deserialize)]
struct Jadwal {
    data: JadwalData,
}
#[derive(Deserialize)]
struct JadwalData {
    daerah: String,
}
#[derive(Deserialize)]
struct Hit {
    lat: String,
    lon: String,
}

fn get_json<T: for<'a> Deserialize<'a>>(
    url: &str,
    query: &[(&str, &str)],
) -> Result<T, ureq::Error> {
    let agent = ureq::Agent::new_with_defaults();
    let mut req = agent.get(url).header("User-Agent", UA);
    for (k, v) in query {
        req = req.query(k, v);
    }
    req.call()?.body_mut().read_json()
}

fn blocked(e: &ureq::Error) -> bool {
    matches!(e, ureq::Error::StatusCode(429 | 403))
}

fn geocode(q: &str) -> Result<Option<(String, String)>, ureq::Error> {
    sleep(NOMINATIM_GAP);
    let hits: Vec<Hit> = get_json(
        NOMINATIM,
        &[
            ("format", "json"),
            ("limit", "1"),
            ("countrycodes", "id"),
            ("q", q),
        ],
    )?;
    Ok(hits.into_iter().next().map(|h| (h.lat, h.lon)))
}

fn csv(f: &str) -> String {
    if f.contains(',') || f.contains('"') {
        format!("\"{}\"", f.replace('"', "\"\""))
    } else {
        f.to_string()
    }
}

fn main() {
    let now = chrono::Local::now();
    let (y, m) = (now.format("%Y").to_string(), now.format("%m").to_string());
    let semua: Semua = get_json(&format!("{MYQURAN}/kota/semua"), &[]).expect("kota/semua");
    println!("id,lokasi,daerah,lat,lon");
    let total = semua.data.len();
    for (i, k) in semua.data.iter().enumerate() {
        sleep(MYQURAN_GAP);
        let url = format!("{MYQURAN}/jadwal/{}/{y}/{m}", k.id);
        let daerah = match get_json::<Jadwal>(&url, &[]).or_else(|_| {
            sleep(Duration::from_secs(2));
            get_json::<Jadwal>(&url, &[])
        }) {
            Ok(j) => j.data.daerah,
            Err(e) => {
                eprintln!("MISSING {} {} (daerah: {e})", k.id, k.lokasi);
                continue;
            }
        };
        let full = normalize::nominatim_query(&k.lokasi, &daerah);
        // fallback: drop province
        let simple = format!("{}, Indonesia", normalize::title(&k.lokasi));
        let mut found = None;
        for (n, q) in [&full, &simple].into_iter().enumerate() {
            match geocode(q) {
                Ok(Some(c)) => {
                    if n == 1 {
                        eprintln!("RETRY-HIT {}", k.id);
                    }
                    found = Some(c);
                    break;
                }
                Ok(None) => {}
                Err(e) if blocked(&e) => {
                    eprintln!("BLOCKED by Nominatim at {} ({e}); stopping", k.id);
                    std::process::exit(2);
                }
                Err(e) => eprintln!("WARN {} {q}: {e}", k.id),
            }
        }
        match found {
            Some((lat, lon)) => {
                println!("{},{},{},{lat},{lon}", k.id, csv(&k.lokasi), csv(&daerah));
            }
            None => eprintln!("MISSING {} {}", k.id, k.lokasi),
        }
        eprintln!("[{}/{total}] {}", i + 1, k.id);
    }
}
