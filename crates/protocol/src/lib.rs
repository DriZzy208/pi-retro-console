//! Messages sent to the launcher over the LAN.
//!
//! Transport: TCP, one JSON object per line (newline-delimited JSON).
//! Every message carries the shared `token` from the launcher config.
//!
//! Any now-playing source (Mac bridge, Last.fm poller, Android companion)
//! only has to produce these messages, so sources are interchangeable.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerState {
    Playing,
    Paused,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration_ms: u64,
    /// `None` when the source can't know it (Last.fm). The launcher then estimates.
    #[serde(default)]
    pub position_ms: Option<u64>,
    pub state: PlayerState,
    #[serde(default)]
    pub art_url: Option<String>,
    /// Cover image bytes (JPEG or PNG), base64. The Mac downloads it so the Pi
    /// needs no internet. Sent once per track; later updates for the same
    /// track leave it out and the launcher keeps the image it already has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art_b64: Option<String>,
    /// True for free-tier ads, so the screen can show "Ad" instead of junk metadata.
    #[serde(default)]
    pub is_ad: bool,
    /// Which source produced this ("mac", "lastfm", ...). Informational.
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Payload {
    /// Track or state changed.
    NowPlaying(NowPlaying),
    /// "My computer is still awake." Used for power management.
    Heartbeat,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    pub token: String,
    #[serde(flatten)]
    pub payload: Payload,
}

impl Envelope {
    pub fn to_line(&self) -> String {
        let mut s = serde_json::to_string(self).expect("serializable");
        s.push('\n');
        s
    }

    pub fn from_line(line: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(line.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_now_playing() {
        let e = Envelope {
            token: "abc".into(),
            payload: Payload::NowPlaying(NowPlaying {
                title: "Song".into(),
                artist: "Artist".into(),
                album: "Album".into(),
                duration_ms: 200_000,
                position_ms: Some(1_000),
                state: PlayerState::Playing,
                art_url: None,
                art_b64: None,
                is_ad: false,
                source: "mac".into(),
            }),
        };
        let back = Envelope::from_line(&e.to_line()).unwrap();
        assert_eq!(e, back);
    }

    #[test]
    fn parses_heartbeat_from_python_bridge_shape() {
        let e = Envelope::from_line(r#"{"token":"t","type":"heartbeat"}"#).unwrap();
        assert_eq!(e.payload, Payload::Heartbeat);
    }

    #[test]
    fn parses_minimal_now_playing() {
        let line = r#"{"token":"t","type":"now_playing","title":"A","artist":"B","state":"paused"}"#;
        let e = Envelope::from_line(line).unwrap();
        match e.payload {
            Payload::NowPlaying(np) => {
                assert_eq!(np.state, PlayerState::Paused);
                assert_eq!(np.position_ms, None);
            }
            _ => panic!("wrong payload"),
        }
    }
}
