//! Playback routing preferences shared by the Nuvio stacks.
use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;
pub const NATIVE_ID: &str = "space.nuvio.webos";
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Android,
    Native,
    Hdmi,
    App,
}
impl Mode {
    pub const ALL: [Self; 4] = [Self::Android, Self::Native, Self::Hdmi, Self::App];
    pub fn label(self) -> &'static str {
        match self {
            Self::Android => "Android device (ADB)",
            Self::Native => "Native Nuvio",
            Self::Hdmi => "HDMI input only",
            Self::App => "Custom webOS app",
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Destination {
    pub mode: Mode,
    // None preserves the existing nuvio-adb/hdmi file.
    pub hdmi: Option<u8>,
    // Empty preserves the existing nuvio-adb/host and port files.
    pub address: String,
    pub app: String,
    pub app_deep_link: bool,
}
pub fn parse_address(text: &str) -> Option<(Ipv4Addr, u16)> {
    let (host, port) = text.trim().split_once(':').unwrap_or((text.trim(), "5555"));
    let host: Ipv4Addr = host.parse().ok()?;
    let port: u16 = port.parse().ok()?;
    (host.is_private() && port != 0).then_some((host, port))
}
pub fn parse_hdmi(text: &str) -> Option<u8> {
    text.trim().parse().ok().filter(|n| (1..=4).contains(n))
}
impl Destination {
    pub fn port(&self, legacy: Option<&str>) -> Option<u8> {
        self.hdmi.filter(|p| (1..=4).contains(p)).or_else(|| legacy.and_then(parse_hdmi))
    }
    pub fn normalize(&mut self) {
        self.hdmi = self.hdmi.filter(|p| (1..=4).contains(p));
        if !self.address.is_empty() {
            if let Some((host, port)) = parse_address(&self.address) {
                self.address = format!("{host}:{port}");
            } else {
                self.address.clear();
            }
        }
    }
}
pub fn title_uri(id: i64) -> Option<String> {
    if !(2..=1_999_999_999_999).contains(&id) { return None; }
    Some(format!("nuvio://{}/tt{:07}", if id % 2 == 0 {"movie"} else {"series"}, id / 2))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_preserve_existing_files() {
        let d: Destination = serde_json::from_str("{}").unwrap();
        assert_eq!(d.mode, Mode::Android);
        assert_eq!(d.port(Some("3\n")), Some(3));
        assert!(d.address.is_empty());
        assert_eq!(d.port(None), None);
    }
    #[test]
    fn overrides_and_validation() {
        let mut d = Destination { hdmi: Some(1), address: "192.168.1.50".into(), ..Default::default() };
        d.normalize();
        assert_eq!(d.port(Some("3")), Some(1));
        assert_eq!(d.address, "192.168.1.50:5555");
        assert_eq!(parse_address("10.1.2.3:5556").unwrap().1, 5556);
        for bad in ["8.8.8.8", "127.0.0.1", "192.168.1.50:0", "10.0.0.2:65536", "10.0.0.2;bad", ""] {
            assert!(parse_address(bad).is_none());
        }
        assert_eq!(title_uri(266186).unwrap(), "nuvio://movie/tt0133093");
        assert_eq!(title_uri(8316221).unwrap(), "nuvio://series/tt4158110");
        assert!(title_uri(-1).is_none());
    }
}
