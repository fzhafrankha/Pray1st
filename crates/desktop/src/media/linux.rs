//! Linux (BELUM DIUJI): MPRIS over the session D-Bus — `Pause` (never `PlayPause`) to every
//! `org.mpris.MediaPlayer2.*` (browsers, Spotify, VLC, mpv with the plugin, …). Players without
//! MPRIS keep playing.
use zbus::blocking::{Connection, Proxy, fdo::DBusProxy};

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

/// Pauses every player (`only_playing == false`) or only those playing now.
fn pause(only_playing: bool) -> zbus::Result<usize> {
    let conn = Connection::session()?;
    let mut n = 0;
    for name in DBusProxy::new(&conn)?.list_names()? {
        if !name.as_str().starts_with(PREFIX) {
            continue;
        }
        let p = Proxy::new(&conn, name.as_str(), PATH, PLAYER)?;
        let playing = p.get_property::<String>("PlaybackStatus").ok().as_deref() == Some("Playing");
        if (playing || !only_playing) && p.call_method("Pause", &()).is_ok() {
            n += 1;
        }
    }
    Ok(n)
}

pub fn pause_all() -> usize {
    match pause(false) {
        Ok(n) => {
            log::info!("media: paused {n}");
            n
        }
        Err(e) => {
            log::info!("media: pause unavailable: {e}");
            0
        }
    }
}

pub fn repause() -> usize {
    let n = pause(true).unwrap_or(0);
    if n > 0 {
        log::info!("media: repaused {n}");
    }
    n
}
