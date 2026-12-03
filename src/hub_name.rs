//! Naming rules shared by every endpoint that addresses a hub.

const MAX_HUB_NAME_LENGTH: usize = 64;

/// Hub names are 1 to 64 characters of ASCII letters, digits, `-` or `_`.
pub fn is_valid_hub_name(hub: &str) -> bool {
    let length_is_valid = (1..=MAX_HUB_NAME_LENGTH).contains(&hub.len());
    length_is_valid
        && hub
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}
