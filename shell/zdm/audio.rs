//! Paper Glass system sound registry and non-blocking OSS playback queue.
//!
//! The UI only enqueues semantic cues. Playback is pumped in bounded chunks from
//! the WM event loop. Missing /dev/dsp or unsupported OSS configuration is a
//! permanent per-session no-op; rendering and apps never own audio devices.

use crate::sys;

pub const AUDIO_SAMPLE_RATE: i32 = 22_050;
pub const AUDIO_CHANNELS: i32 = 1;
pub const AUDIO_MAX_WAV_BYTES: usize = 32_768;
pub const AUDIO_QUEUE_CAPACITY: usize = 8;
const AUDIO_DATA_OFFSET: usize = 44;
const AUDIO_WRITE_CHUNK: usize = 2_048;
const CUE_COOLDOWN_MS: u64 = 140;
const GLOBAL_COOLDOWN_MS: u64 = 55;

// Linux OSS soundcard.h: _SIOWR('P', nr, int), x86_64.
const SNDCTL_DSP_SPEED: usize = 0xC004_5002;
const SNDCTL_DSP_SETFMT: usize = 0xC004_5005;
const SNDCTL_DSP_CHANNELS: usize = 0xC004_5006;
const AFMT_S16_LE: i32 = 0x0010;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AudioCue {
    OpenOs = 0,
    WindowOpen = 1,
    PopupOpen = 2,
    Notify = 3,
    Alert = 4,
    Sleep = 5,
    Restart = 6,
    Shutdown = 7,
}

impl AudioCue {
    pub const ALL: [Self; 8] = [
        Self::OpenOs, Self::WindowOpen, Self::PopupOpen, Self::Notify,
        Self::Alert, Self::Sleep, Self::Restart, Self::Shutdown,
    ];

    pub const fn id(self) -> u8 { self as u8 }

    pub const fn filename(self) -> &'static [u8] {
        match self {
            Self::OpenOs => b"/usr/share/sounds/paper-glass/open_os.wav\0",
            Self::WindowOpen => b"/usr/share/sounds/paper-glass/window_open.wav\0",
            Self::PopupOpen => b"/usr/share/sounds/paper-glass/popup_open.wav\0",
            Self::Notify => b"/usr/share/sounds/paper-glass/notify.wav\0",
            Self::Alert => b"/usr/share/sounds/paper-glass/alert.wav\0",
            Self::Sleep => b"/usr/share/sounds/paper-glass/sleep.wav\0",
            Self::Restart => b"/usr/share/sounds/paper-glass/restart.wav\0",
            Self::Shutdown => b"/usr/share/sounds/paper-glass/shutdown.wav\0",
        }
    }

    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::OpenOs),
            1 => Some(Self::WindowOpen),
            2 => Some(Self::PopupOpen),
            3 => Some(Self::Notify),
            4 => Some(Self::Alert),
            5 => Some(Self::Sleep),
            6 => Some(Self::Restart),
            7 => Some(Self::Shutdown),
            _ => None,
        }
    }
}

pub struct AudioCuePlayer {
    queue: [u8; AUDIO_QUEUE_CAPACITY],
    queue_head: usize,
    queue_len: usize,
    last_cue_ms: [u64; 8],
    cue_seen: [bool; 8],
    last_any_ms: u64,
    any_seen: bool,
    coalesced: u32,
    dropped: u32,
    backend_state: u8, // 0 = unknown, 1 = ready, 2 = unavailable
    device_fd: isize,
    wav: [u8; AUDIO_MAX_WAV_BYTES],
    data_len: usize,
    data_offset: usize,
}

impl AudioCuePlayer {
    pub const fn new() -> Self {
        Self {
            queue: [0; AUDIO_QUEUE_CAPACITY],
            queue_head: 0,
            queue_len: 0,
            last_cue_ms: [0; 8],
            cue_seen: [false; 8],
            last_any_ms: 0,
            any_seen: false,
            coalesced: 0,
            dropped: 0,
            backend_state: 0,
            device_fd: -1,
            wav: [0; AUDIO_MAX_WAV_BYTES],
            data_len: 0,
            data_offset: 0,
        }
    }

    /// Enqueue only. This function never opens devices, reads files, or waits.
    pub fn trigger(&mut self, cue: AudioCue, now_ms: u64) -> bool {
        let id = cue.id() as usize;
        if self.cue_seen[id] && now_ms.saturating_sub(self.last_cue_ms[id]) < CUE_COOLDOWN_MS {
            self.coalesced = self.coalesced.saturating_add(1);
            return false;
        }
        if self.any_seen && now_ms.saturating_sub(self.last_any_ms) < GLOBAL_COOLDOWN_MS {
            self.coalesced = self.coalesced.saturating_add(1);
            return false;
        }
        let mut i = 0usize;
        while i < self.queue_len {
            let slot = (self.queue_head + i) % AUDIO_QUEUE_CAPACITY;
            if self.queue[slot] == cue.id() {
                self.coalesced = self.coalesced.saturating_add(1);
                self.last_cue_ms[id] = now_ms;
                self.cue_seen[id] = true;
                self.last_any_ms = now_ms;
                self.any_seen = true;
                return false;
            }
            i += 1;
        }
        if self.queue_len == AUDIO_QUEUE_CAPACITY {
            self.dropped = self.dropped.saturating_add(1);
            return false;
        }
        let tail = (self.queue_head + self.queue_len) % AUDIO_QUEUE_CAPACITY;
        self.queue[tail] = cue.id();
        self.queue_len += 1;
        self.last_cue_ms[id] = now_ms;
        self.cue_seen[id] = true;
        self.last_any_ms = now_ms;
        self.any_seen = true;
        true
    }

    pub const fn pending(&self) -> usize { self.queue_len }
    pub const fn coalesced(&self) -> u32 { self.coalesced }
    pub const fn dropped(&self) -> u32 { self.dropped }
    pub const fn backend_available(&self) -> bool { self.backend_state == 1 }
    pub const fn is_idle(&self) -> bool { self.queue_len == 0 && self.data_len == 0 }

    fn disable_backend(&mut self) {
        if self.device_fd >= 0 {
            unsafe { let _ = sys::close(self.device_fd); }
        }
        self.device_fd = -1;
        self.backend_state = 2;
        self.queue_len = 0;
        self.data_len = 0;
        self.data_offset = 0;
    }

    unsafe fn init_backend(&mut self) -> bool {
        if self.backend_state == 1 { return true; }
        if self.backend_state == 2 { return false; }
        let fd = sys::openat(b"/dev/dsp\0".as_ptr(), sys::O_WRONLY | sys::O_NONBLOCK, 0);
        if fd < 0 {
            self.disable_backend();
            return false;
        }
        let mut format = AFMT_S16_LE;
        let mut channels = AUDIO_CHANNELS;
        let mut rate = AUDIO_SAMPLE_RATE;
        if sys::ioctl(fd, SNDCTL_DSP_SETFMT, &mut format as *mut i32 as usize) < 0
            || format != AFMT_S16_LE
            || sys::ioctl(fd, SNDCTL_DSP_CHANNELS, &mut channels as *mut i32 as usize) < 0
            || channels != AUDIO_CHANNELS
            || sys::ioctl(fd, SNDCTL_DSP_SPEED, &mut rate as *mut i32 as usize) < 0
            || (rate - AUDIO_SAMPLE_RATE).abs() > 1
        {
            let _ = sys::close(fd);
            self.disable_backend();
            return false;
        }
        self.device_fd = fd;
        self.backend_state = 1;
        true
    }

    unsafe fn load_next_wav(&mut self) -> bool {
        while self.queue_len != 0 {
            let id = self.queue[self.queue_head];
            self.queue_head = (self.queue_head + 1) % AUDIO_QUEUE_CAPACITY;
            self.queue_len -= 1;
            let Some(cue) = AudioCue::from_id(id) else { continue; };
            let fd = sys::openat(cue.filename().as_ptr(), sys::O_RDONLY, 0);
            if fd < 0 { continue; }
            let mut used = 0usize;
            let mut invalid = false;
            loop {
                if used == AUDIO_MAX_WAV_BYTES {
                    invalid = true;
                    break;
                }
                let n = sys::read(fd, self.wav[used..].as_mut_ptr(), AUDIO_MAX_WAV_BYTES - used);
                if n < 0 { invalid = true; break; }
                if n == 0 { break; }
                used += n as usize;
            }
            let _ = sys::close(fd);
            if invalid || used < AUDIO_DATA_OFFSET || &self.wav[0..4] != b"RIFF"
                || &self.wav[8..12] != b"WAVE" || &self.wav[12..16] != b"fmt "
                || u16::from_le_bytes([self.wav[20], self.wav[21]]) != 1
                || u16::from_le_bytes([self.wav[22], self.wav[23]]) != 1
                || u32::from_le_bytes([self.wav[24], self.wav[25], self.wav[26], self.wav[27]]) != AUDIO_SAMPLE_RATE as u32
                || u16::from_le_bytes([self.wav[32], self.wav[33]]) != 2
                || u16::from_le_bytes([self.wav[34], self.wav[35]]) != 16
                || &self.wav[36..40] != b"data"
            {
                continue;
            }
            let data_len = u32::from_le_bytes([self.wav[40], self.wav[41], self.wav[42], self.wav[43]]) as usize;
            if data_len == 0 || data_len % 2 != 0 || data_len > used - AUDIO_DATA_OFFSET {
                continue;
            }
            self.data_len = data_len;
            self.data_offset = 0;
            return true;
        }
        false
    }

    /// Replace pending UI cues with a power-transition cue, bypassing UI cooldowns.
    pub fn trigger_urgent(&mut self, cue: AudioCue, now_ms: u64) {
        self.queue_head = 0;
        self.queue_len = 1;
        self.queue[0] = cue.id();
        self.data_len = 0;
        self.data_offset = 0;
        let id = cue.id() as usize;
        self.last_cue_ms[id] = now_ms;
        self.cue_seen[id] = true;
        self.last_any_ms = now_ms;
        self.any_seen = true;
    }

    /// Write at most one small chunk. Called from the WM's normal event loop.
    /// EAGAIN/EINTR simply defer the remainder to the next frame.
    pub unsafe fn pump(&mut self) {
        if !self.init_backend() { return; }
        if self.data_offset >= self.data_len {
            self.data_len = 0;
            self.data_offset = 0;
            if !self.load_next_wav() { return; }
        }
        let remaining = self.data_len - self.data_offset;
        let count = remaining.min(AUDIO_WRITE_CHUNK) & !1usize;
        if count == 0 { return; }
        let ptr = self.wav[AUDIO_DATA_OFFSET + self.data_offset..].as_ptr();
        let written = sys::write(self.device_fd, ptr, count);
        if written > 0 {
            if written as usize % 2 != 0 {
                self.disable_backend();
                return;
            }
            self.data_offset += (written as usize).min(count);
        } else if written == -11 || written == -4 {
            return;
        } else if written == 0 {
            return;
        } else {
            self.disable_backend();
        }
    }
}

pub static mut AUDIO: AudioCuePlayer = AudioCuePlayer::new();

pub fn trigger(cue: AudioCue, now_ms: u64) -> bool {
    unsafe { AUDIO.trigger(cue, now_ms) }
}

pub unsafe fn pump() {
    AUDIO.pump();
}

/// Power transitions may drain one short cue before invoking reboot/poweroff.
/// Normal UI events never call this bounded wait path.
pub fn play_transition(cue: AudioCue, max_wait_ms: u64) {
    let start = unsafe { sys::mono_ms() };
    unsafe { AUDIO.trigger_urgent(cue, start); }
    loop {
        unsafe {
            AUDIO.pump();
            if AUDIO.is_idle() || sys::mono_ms().saturating_sub(start) >= max_wait_ms {
                break;
            }
            sys::sleep_ms(4);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cue_ids_and_asset_paths_are_stable() {
        assert_eq!(AudioCue::ALL.len(), 8);
        for cue in AudioCue::ALL {
            assert_eq!(AudioCue::from_id(cue.id()), Some(cue));
            assert!(cue.filename().ends_with(b".wav\0"));
        }
        assert_eq!(AudioCue::from_id(8), None);
    }

    #[test]
    fn repeated_popup_cues_are_coalesced_and_rate_limited() {
        let mut player = AudioCuePlayer::new();
        assert!(player.trigger(AudioCue::PopupOpen, 1000));
        assert!(!player.trigger(AudioCue::PopupOpen, 1050));
        assert_eq!(player.pending(), 1);
        assert_eq!(player.coalesced(), 1);
        assert!(!player.trigger(AudioCue::PopupOpen, 1200));
        assert_eq!(player.pending(), 1);
    }

    #[test]
    fn different_cues_respect_global_spacing() {
        let mut player = AudioCuePlayer::new();
        assert!(player.trigger(AudioCue::Notify, 1000));
        assert!(!player.trigger(AudioCue::Alert, 1020));
        assert!(player.trigger(AudioCue::Alert, 1100));
        assert_eq!(player.pending(), 2);
    }

    #[test]
    fn full_queue_coalesces_duplicate_cues_without_growth() {
        let mut player = AudioCuePlayer::new();
        let cues = [AudioCue::OpenOs, AudioCue::WindowOpen, AudioCue::PopupOpen,
                    AudioCue::Notify, AudioCue::Alert, AudioCue::Sleep,
                    AudioCue::Restart, AudioCue::Shutdown];
        for (i, cue) in cues.iter().enumerate() {
            assert!(player.trigger(*cue, 1000 + i as u64 * 100));
        }
        assert_eq!(player.pending(), AUDIO_QUEUE_CAPACITY);
        assert!(!player.trigger(AudioCue::OpenOs, 3000));
        assert_eq!(player.dropped(), 0);
        assert_eq!(player.coalesced(), 1);
    }

    #[test]
    fn urgent_power_cue_replaces_queued_ui_cues() {
        let mut player = AudioCuePlayer::new();
        assert!(player.trigger(AudioCue::PopupOpen, 1000));
        player.trigger_urgent(AudioCue::Shutdown, 1010);
        assert_eq!(player.pending(), 1);
        assert_eq!(player.queue[player.queue_head], AudioCue::Shutdown.id());
    }

    #[test]
    fn absent_audio_backend_is_a_silent_noop() {
        let mut player = AudioCuePlayer::new();
        assert!(player.trigger(AudioCue::Notify, 1000));
        unsafe { player.pump(); }
        assert!(!player.backend_available());
        assert_eq!(player.pending(), 0);
    }
}
