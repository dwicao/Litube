//! Picture-in-picture availability. Port of the pure rule in `core/PipSupport.kt`
//! (the Android feature probe itself stays in the shell).

/// Android O is API 26.
pub const PIP_MIN_SDK: i32 = 26;

pub fn available(sdk: i32, device_supports_pip: bool, enabled: bool) -> bool {
    sdk >= PIP_MIN_SDK && device_supports_pip && enabled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_o_device_and_setting() {
        assert!(available(26, true, true));
        assert!(available(36, true, true));
        assert!(!available(25, true, true));
        assert!(!available(36, false, true));
        assert!(!available(36, true, false));
    }
}
