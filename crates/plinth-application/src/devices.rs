//! Which panel is which: the one of this computer, and those of the devices.

/// The id of a device: 16 bytes, in lowercase hexadecimal.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeviceId(String);

impl DeviceId {
    /// `None` if `raw` is not 16 bytes in lowercase hexadecimal.
    pub fn new(raw: &str) -> Option<Self> {
        let is_hex = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
        (raw.len() == 32 && raw.bytes().all(is_hex)).then(|| Self(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whose panel it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanelId {
    /// The one of this computer.
    Screen,
    Device(DeviceId),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_id_is_sixteen_bytes_in_hexadecimal() {
        let raw = "00112233445566778899aabbccddeeff";
        assert_eq!(DeviceId::new(raw).expect("it is one").as_str(), raw);

        for not_one in [
            "",
            "00112233445566778899aabbccddeef",
            "00112233445566778899aabbccddeeff0",
            // The same bytes written in two ways would be two devices.
            "00112233445566778899AABBCCDDEEFF",
            "00112233445566778899aabbccddeefg",
            " 0112233445566778899aabbccddeeff",
            "+0112233445566778899aabbccddeeff",
            // 32 bytes, and not 32 characters.
            "00112233445566778899aabbccddeeñ",
        ] {
            assert_eq!(DeviceId::new(not_one), None, "`{not_one}`");
        }
    }
}
