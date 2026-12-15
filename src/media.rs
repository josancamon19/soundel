//! macOS Now Playing and remote playback commands for live sessions.

use std::ptr::NonNull;
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use std::thread;

use block2::RcBlock;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2_foundation::{ns_string, NSDate, NSDefaultRunLoopMode, NSMutableDictionary, NSNumber, NSRunLoop, NSString};
use objc2_media_player::{
    MPMediaItemPropertyArtist, MPMediaItemPropertyPlaybackDuration, MPMediaItemPropertyTitle, MPNowPlayingInfoCenter,
    MPNowPlayingInfoPropertyElapsedPlaybackTime, MPNowPlayingInfoPropertyIsLiveStream,
    MPNowPlayingInfoPropertyPlaybackRate, MPNowPlayingPlaybackState, MPRemoteCommand, MPRemoteCommandCenter,
    MPRemoteCommandEvent, MPRemoteCommandHandlerStatus as HandlerStatus,
};

use crate::engine::{Direction, Status};
use crate::session::Command;

/// Owned by the main thread for the lifetime of the live player.
pub struct Controls {
    info: Retained<MPNowPlayingInfoCenter>,
    targets: Vec<(Retained<MPRemoteCommand>, Retained<AnyObject>)>,
    last: Option<(&'static str, bool)>,
}

impl Controls {
    pub fn new(tx: &Sender<Command>) -> Self {
        // SAFETY: We use the process's shared centers on the main thread. The copied
        // handlers own their senders and never borrow the UI or the audio session.
        autoreleasepool(|_| unsafe {
            let center = MPRemoteCommandCenter::sharedCommandCenter();
            let mut targets = Vec::new();
            for (remote, cmd) in [
                (center.playCommand(), Command::Play),
                (center.pauseCommand(), Command::Pause),
                (center.togglePlayPauseCommand(), Command::TogglePause),
                // A headset stop leaves the soundscape available for a later Play.
                (center.stopCommand(), Command::Pause),
                (center.nextTrackCommand(), Command::Skip(Direction::Next)),
                (center.previousTrackCommand(), Command::Skip(Direction::Previous)),
            ] {
                let tx = tx.clone();
                let block = RcBlock::new(move |_: NonNull<MPRemoteCommandEvent>| match tx.send(cmd) {
                    Ok(()) => HandlerStatus::Success,
                    Err(_) => HandlerStatus::CommandFailed,
                });
                let token = remote.addTargetWithHandler(&block);
                // Wait for the first audio snapshot to tell us whether we can skip.
                remote.setEnabled(!matches!(cmd, Command::Skip(_)));
                targets.push((remote, token));
            }
            Self { info: MPNowPlayingInfoCenter::defaultCenter(), targets, last: None }
        })
    }

    /// MediaPlayer dispatches remote commands on the main queue. Keep terminal
    /// writes on a separate thread so even a blocked terminal can still be paused.
    pub fn run<T: Send>(mut self, status: &Mutex<Status>, ui: impl FnOnce() -> T + Send) -> T {
        thread::scope(|scope| {
            let terminal = scope.spawn(ui);
            while !terminal.is_finished() {
                let st = *status.lock().unwrap();
                autoreleasepool(|_| {
                    self.publish(&st);
                    // SAFETY: This loop runs on the main thread. Wake for commands
                    // immediately, or after 50 ms to check for keyboard changes.
                    let until = NSDate::dateWithTimeIntervalSinceNow(0.05);
                    unsafe { NSRunLoop::mainRunLoop().runMode_beforeDate(NSDefaultRunLoopMode, &until) };
                });
            }
            terminal.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        })
    }

    fn publish(&mut self, st: &Status) {
        let state = (st.mode, st.paused);
        if st.mode.is_empty() || self.last == Some(state) {
            return;
        }
        self.last = Some(state);
        // SAFETY: This is the main thread, and the dictionary uses MediaPlayer's
        // documented string and number types.
        unsafe {
            let center = MPRemoteCommandCenter::sharedCommandCenter();
            center.nextTrackCommand().setEnabled(st.has_sections());
            center.previousTrackCommand().setEnabled(st.has_sections());
            self.info.setNowPlayingInfo(Some(&now_playing(st)));
            self.info.setPlaybackState(if st.paused {
                MPNowPlayingPlaybackState::Paused
            } else {
                MPNowPlayingPlaybackState::Playing
            });
        }
    }
}

impl Drop for Controls {
    fn drop(&mut self) {
        // SAFETY: Each token is removed from the command that returned it.
        autoreleasepool(|_| unsafe {
            for (remote, token) in &self.targets {
                remote.removeTarget(Some(token));
            }
            self.info.setPlaybackState(MPNowPlayingPlaybackState::Stopped);
            self.info.setNowPlayingInfo(None);
        });
    }
}

type Info = NSMutableDictionary<NSString, AnyObject>;

fn now_playing(st: &Status) -> Retained<Info> {
    let info = Info::new();
    // SAFETY: These are MediaPlayer's NSString keys, with the value types it specifies.
    unsafe {
        info.insert(MPMediaItemPropertyTitle, &NSString::from_str(st.mode).capitalizedString());
        info.insert(MPMediaItemPropertyArtist, ns_string!("Soundel"));
        info.insert(MPNowPlayingInfoPropertyPlaybackRate, &NSNumber::new_f64(if st.paused { 0.0 } else { 1.0 }));
        if let Some(remaining) = st.ends_in {
            info.insert(MPMediaItemPropertyPlaybackDuration, &NSNumber::new_f64(st.elapsed + remaining));
            info.insert(MPNowPlayingInfoPropertyElapsedPlaybackTime, &NSNumber::new_f64(st.elapsed));
        } else {
            info.insert(MPNowPlayingInfoPropertyIsLiveStream, &NSNumber::new_bool(true));
        }
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(info: &Info, key: &NSString) -> Option<f64> {
        info.objectForKey(key)?.downcast_ref::<NSNumber>().map(NSNumber::doubleValue)
    }

    #[test]
    fn now_playing_distinguishes_live_playback_from_a_paused_timed_session() {
        let st = Status { mode: "focus", elapsed: 15.0, ..Status::default() };
        let live = now_playing(&st);
        let paused = now_playing(&Status { paused: true, ends_in: Some(45.0), ..st });
        // SAFETY: These keys are constant NSStrings exported by MediaPlayer.
        unsafe {
            assert_eq!(number(&live, MPNowPlayingInfoPropertyPlaybackRate), Some(1.0));
            assert_eq!(number(&live, MPNowPlayingInfoPropertyIsLiveStream), Some(1.0));
            assert_eq!(number(&live, MPMediaItemPropertyPlaybackDuration), None);
            assert_eq!(number(&paused, MPNowPlayingInfoPropertyPlaybackRate), Some(0.0));
            assert_eq!(number(&paused, MPNowPlayingInfoPropertyElapsedPlaybackTime), Some(15.0));
            assert_eq!(number(&paused, MPMediaItemPropertyPlaybackDuration), Some(60.0));
        }
    }
}
