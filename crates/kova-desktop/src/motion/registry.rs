use windows_registry::CURRENT_USER;

const DESKTOP: &str = r"Control Panel\Desktop";
const PREFERENCES: &str = "UserPreferencesMask";
const ANIMATIONS: (usize, u8) = (4, 0x02);

pub fn wants_less() -> bool {
    CURRENT_USER
        .open(DESKTOP)
        .and_then(|desktop| desktop.get_value(PREFERENCES))
        .is_ok_and(|mask| {
            let (byte, bit) = ANIMATIONS;
            mask.get(byte).is_some_and(|flags| flags & bit == 0)
        })
}
