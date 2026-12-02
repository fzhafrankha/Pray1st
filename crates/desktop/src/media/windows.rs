//! Windows (BELUM DIUJI): every Global System Media Transport Controls session (the players
//! shown in the volume flyout: browsers, Spotify, Media Player, …) gets `TryPauseAsync`, never
//! a play/pause toggle. Players without media controls keep playing.
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};

/// Pauses every session (`only_playing == false`) or only those playing now.
fn pause(only_playing: bool) -> windows::core::Result<usize> {
    let sessions = Manager::RequestAsync()?.join()?.GetSessions()?;
    let mut n = 0;
    for s in &sessions {
        let playing = s.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing;
        if (playing || !only_playing) && s.TryPauseAsync()?.join()? {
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
