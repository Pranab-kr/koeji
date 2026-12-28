//! Fixed messages shared by the desktop clients and daemon.
#[cfg(windows)]
pub mod ipc;
#[cfg(target_os = "linux")]
#[path = "unix_ipc.rs"]
pub mod ipc;

pub const SAMPLE: &str = "Hello from Koeji.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Command {
    Status,
    Toggle,
    Start,
    Stop,
    Cancel,
    Copy,
    Retry,
    Quit,
    Unload,
}

impl Command {
    pub const NAMES: [&'static str; 9] = [
        "status",
        "toggle",
        "start",
        "stop",
        "cancel",
        "copy-last",
        "retry",
        "quit",
        "unload",
    ];
    pub fn from_id(id: usize) -> Option<Self> {
        use Command::*;
        [
            Status, Toggle, Start, Stop, Cancel, Copy, Retry, Quit, Unload,
        ]
        .get(id)
        .copied()
    }
    pub fn parse(name: &str) -> Option<Self> {
        Self::from_id(Self::NAMES.iter().position(|s| *s == name)?)
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum State {
    #[default]
    Idle,
    Recording,
    Ready,
    Copied,
    Sent,
    Failed,
    Transcribing,
    Cleaning,
    MissingKey,
    MicError,
    Empty,
    Limit,
    Unauthorized,
    RateLimited,
    Timeout,
    Network,
    Rejected,
    CleanupFailed,
    NoLast,
    Opening,
    LocalError,
    MissingTools,
}
impl State {
    pub fn decode(value: u8) -> Option<Self> {
        use State::*;
        [
            Idle,
            Recording,
            Ready,
            Copied,
            Sent,
            Failed,
            Transcribing,
            Cleaning,
            MissingKey,
            MicError,
            Empty,
            Limit,
            Unauthorized,
            RateLimited,
            Timeout,
            Network,
            Rejected,
            CleanupFailed,
            NoLast,
            Opening,
            LocalError,
            MissingTools,
        ]
        .get(value as usize)
        .copied()
    }
    pub fn busy(self) -> bool {
        matches!(
            self,
            Self::Opening | Self::Recording | Self::Transcribing | Self::Cleaning
        )
    }
    pub fn recoverable(self) -> bool {
        matches!(
            self,
            Self::Ready
                | Self::Copied
                | Self::Sent
                | Self::Failed
                | Self::CleanupFailed
                | Self::MissingTools
        )
    }
    pub fn label(self) -> &'static str {
        use State::*;
        match self {
            Idle => "Ready",
            MissingTools => "Missing Linux paste tools",
            LocalError => "Check local model setup",
            Opening => "Opening microphone",
            Recording => "Recording",
            Ready => "Couldn’t paste · choose a text field",
            Copied => "Copied",
            Sent => "Paste sent",
            Failed => "Couldn’t paste",
            Transcribing => "Transcribing",
            Cleaning => "Rewriting",
            MissingKey => "Set transcription provider key",
            MicError => "Check microphone access or device",
            Empty => "No speech detected",
            Limit => "Recording limit reached (2 min)",
            Unauthorized => "Check your Provider key",
            RateLimited => "Provider rate limit • try later",
            Timeout => "Provider timed out",
            Network => "Cannot connect to Provider",
            Rejected => "Provider rejected request • check model",
            CleanupFailed => "Rewrite failed • raw ready",
            NoLast => "No previous transcript",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Snapshot {
    pub state: State,
    pub level: u8,
    pub simulated: bool,
    pub clean: bool,
}
impl Snapshot {
    pub fn encode(self) -> [u8; 4] {
        [
            self.state as u8,
            self.level,
            self.simulated as u8,
            self.clean as u8,
        ]
    }
    pub fn decode(bytes: [u8; 4]) -> Option<Self> {
        Some(Self {
            state: State::decode(bytes[0])?,
            level: bytes[1],
            simulated: bytes[2] != 0,
            clean: bytes[3] != 0,
        })
    }
}

#[derive(Default)]
pub struct Session {
    pub state: State,
    pub last: Option<String>,
    id: u64,
}
impl Session {
    pub fn begin(&mut self) -> Option<u64> {
        if self.state.busy() {
            return None;
        }
        self.id += 1;
        self.state = State::Opening;
        Some(self.id)
    }
    pub fn cancel(&mut self) {
        self.id += 1;
        self.state = State::Idle;
    }
    pub fn current(&self, id: u64) -> bool {
        self.id == id && self.state.busy()
    }
    pub fn complete(&mut self, id: u64, text: String, clean_failed: bool) -> bool {
        if !self.current(id) {
            return false;
        }
        self.last = Some(text);
        self.state = if clean_failed {
            State::CleanupFailed
        } else {
            State::Ready
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protocol() {
        for (id, name) in Command::NAMES.iter().enumerate() {
            assert_eq!(Command::parse(name).unwrap() as usize, id);
        }
        for i in 0..=State::MissingTools as u8 {
            assert_eq!(State::decode(i).unwrap() as u8, i)
        }
        assert_eq!(State::decode(255), None);
    }
    #[test]
    fn cancelled_work_cannot_replace_previous_result() {
        let mut s = Session::default();
        let first = s.begin().unwrap();
        assert!(s.complete(first, "previous".into(), false));
        let old = s.begin().unwrap();
        assert!(s.begin().is_none());
        s.cancel();
        let new = s.begin().unwrap();
        assert!(!s.complete(old, "late".into(), false));
        assert_eq!(s.last.as_deref(), Some("previous"));
        assert!(s.complete(new, "raw".into(), true));
        assert_eq!(s.state, State::CleanupFailed);
        assert!(!s.complete(new, "duplicate".into(), false));
    }
}
pub mod format;
pub mod history;
pub mod profile;
pub mod rules;
