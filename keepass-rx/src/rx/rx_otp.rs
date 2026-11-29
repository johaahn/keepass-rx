//! Two-factor settings of an entry. The entry stores an `otpauth://` link in
//! the `otp` field; the edit pages show its parts as separate settings, and
//! this module splits the link and builds it again.

use std::fmt::Write;
use std::str::FromStr;

use anyhow::{Result, anyhow};
use gettextrs::gettext;
use keepass::db::{TOTP as KeePassTOTP, TOTPAlgorithm};
use serde::{Deserialize, Serialize};
use totp_rs::{Secret, TOTP};

use crate::crypto::locking::SecretText;

const STEAM_ISSUER: &str = "Steam";
const STEAM_DIGITS: u32 = 5;
const DEFAULT_DIGITS: u32 = 6;
const DEFAULT_PERIOD: u64 = 30;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RxOtpKind {
    #[default]
    Totp,
    Steam,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RxOtpAlgorithm {
    #[default]
    Sha1,
    Sha256,
    Sha512,
}

impl RxOtpAlgorithm {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Sha1 => "SHA1",
            Self::Sha256 => "SHA256",
            Self::Sha512 => "SHA512",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "SHA1" => Some(Self::Sha1),
            "SHA256" => Some(Self::Sha256),
            "SHA512" => Some(Self::Sha512),
            _ => None,
        }
    }
}

impl RxOtpKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Totp => "totp",
            Self::Steam => "steam",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "totp" => Some(Self::Totp),
            "steam" => Some(Self::Steam),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RxOtpEdit {
    /// Removes the code from the entry; the other settings are ignored.
    pub remove: bool,
    pub secret: SecretText,
    pub kind: RxOtpKind,
    pub digits: u32,
    pub period: u64,
    pub algorithm: RxOtpAlgorithm,
    pub issuer: String,
    pub account: String,
}

pub fn is_steam_link(link: &str) -> bool {
    link.starts_with("otpauth://totp/Steam:") || link.contains("encoder=steam")
}

fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = bytes
            .get(index + 1..index + 3)
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (bytes[index], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                index += 3;
            }
            (byte, _) => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn normalize_secret(secret: &str) -> Option<String> {
    let secret: String = secret
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '=')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let valid = !secret.is_empty()
        && Secret::Encoded(secret.clone())
            .to_bytes()
            .is_ok_and(|bytes| !bytes.is_empty());
    valid.then_some(secret)
}

impl RxOtpEdit {
    /// Settings for a new code on an entry with this title and username.
    pub fn new(issuer: &str, account: &str) -> Self {
        Self {
            remove: false,
            secret: SecretText::default(),
            kind: RxOtpKind::Totp,
            digits: DEFAULT_DIGITS,
            period: DEFAULT_PERIOD,
            algorithm: RxOtpAlgorithm::Sha1,
            issuer: issuer.to_string(),
            account: account.to_string(),
        }
    }

    pub fn removal() -> Self {
        Self {
            remove: true,
            ..Self::new("", "")
        }
    }

    /// Splits an `otpauth://` link into its settings.
    pub fn split(link: &str) -> Option<Self> {
        let totp = KeePassTOTP::from_str(link).ok()?;
        let label = decode(&totp.label);
        let (label_issuer, account) = match label.split_once(':') {
            Some((issuer, account)) => (Some(issuer.trim()), account.trim()),
            None => (None, label.trim()),
        };
        let steam = is_steam_link(link);
        let issuer = totp
            .issuer
            .clone()
            .or(label_issuer.map(str::to_string))
            .unwrap_or_default();
        Some(Self {
            remove: false,
            secret: SecretText::from(totp.get_secret().trim_end_matches('=')),
            kind: if steam { RxOtpKind::Steam } else { RxOtpKind::Totp },
            digits: totp.digits,
            period: totp.period,
            algorithm: match totp.algorithm {
                TOTPAlgorithm::Sha256 => RxOtpAlgorithm::Sha256,
                TOTPAlgorithm::Sha512 => RxOtpAlgorithm::Sha512,
                _ => RxOtpAlgorithm::Sha1,
            },
            issuer,
            account: account.to_string(),
        })
    }

    /// The problem with these settings, as a message for the page.
    pub fn problem(&self) -> Option<String> {
        if self.remove {
            return None;
        }
        if self.secret.trim().is_empty() {
            return Some(gettext("Enter the setup key"));
        }
        if normalize_secret(&self.secret).is_none() {
            return Some(gettext("The setup key is not valid"));
        }
        if self.kind == RxOtpKind::Totp && !(6..=10).contains(&self.digits) {
            return Some(gettext("A code has 6 to 10 digits"));
        }
        if self.kind == RxOtpKind::Totp && !(1..=3600).contains(&self.period) {
            return Some(gettext("The period is 1 to 3600 seconds"));
        }
        None
    }

    /// Builds the `otpauth://` link in the layout KeePassXC writes.
    pub fn link(&self) -> Result<SecretText, String> {
        if let Some(problem) = self.problem() {
            return Err(problem);
        }
        let secret = normalize_secret(&self.secret).unwrap_or_default();
        let link = match self.kind {
            RxOtpKind::Steam => [
                format!("otpauth://totp/{STEAM_ISSUER}:{}", encode(&self.account)),
                format!("?secret={secret}&period={DEFAULT_PERIOD}&digits={STEAM_DIGITS}"),
                format!("&issuer={STEAM_ISSUER}&encoder=steam"),
            ]
            .concat(),
            RxOtpKind::Totp => {
                let issuer = encode(&self.issuer);
                let label = match issuer.is_empty() {
                    true => encode(&self.account),
                    false => format!("{issuer}:{}", encode(&self.account)),
                };
                let mut link = format!(
                    "otpauth://totp/{label}?secret={secret}&period={}&digits={}",
                    self.period, self.digits
                );
                if !issuer.is_empty() {
                    let _ = write!(link, "&issuer={issuer}");
                }
                if self.algorithm != RxOtpAlgorithm::Sha1 {
                    let _ = write!(link, "&algorithm={}", self.algorithm.as_str());
                }
                link
            }
        };
        KeePassTOTP::from_str(&link)
            .map(|_| SecretText::from(link))
            .map_err(|_| gettext("The setup key is not valid"))
    }
}

/// The current code of a link and the seconds it stays valid.
pub fn otp_code(link: &str) -> Result<(String, u64)> {
    let otp = KeePassTOTP::from_str(link)?;
    let code = otp.value_now()?;
    let digits = match is_steam_link(link) {
        true => steam_code(&otp.get_secret())?,
        false => code.code,
    };
    Ok((digits, code.valid_for.as_secs()))
}

pub fn steam_code(secret: &str) -> Result<String> {
    let secret = normalize_secret(secret).ok_or(anyhow!("No Steam secret in OTP"))?;
    Ok(TOTP::new_steam(Secret::Encoded(secret).to_bytes()?).generate_current()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaced_lowercase_key_builds_a_working_link() {
        let mut otp = RxOtpEdit::new("Example", "bob@example.com");
        otp.secret = SecretText::from("jbsw y3dp ehpk 3pxp");
        let link = otp.link().unwrap();
        let expected = [
            "otpauth://totp/Example:bob%40example.com",
            "?secret=JBSWY3DPEHPK3PXP&period=30&digits=6&issuer=Example",
        ];
        assert_eq!(&*link, expected.concat());
        let (code, valid_for) = otp_code(&link).unwrap();
        assert_eq!(code.len(), 6);
        assert!(valid_for <= 30);
    }

    #[test]
    fn link_splits_into_settings_and_back() {
        let link = [
            "otpauth://totp/Ex:bob?secret=JBSWY3DPEHPK3PXP",
            "&digits=8&period=60&algorithm=SHA256&issuer=Ex",
        ]
        .concat();
        let otp = RxOtpEdit::split(&link).unwrap();
        assert_eq!(&*otp.secret, "JBSWY3DPEHPK3PXP");
        assert_eq!((otp.digits, otp.period), (8, 60));
        assert_eq!(otp.algorithm, RxOtpAlgorithm::Sha256);
        assert_eq!((otp.issuer.as_str(), otp.account.as_str()), ("Ex", "bob"));
        assert_eq!(RxOtpEdit::split(&otp.link().unwrap()), Some(otp));
    }

    #[test]
    fn steam_link_has_five_digits() {
        let mut otp = RxOtpEdit::new("ignored", "gamer");
        otp.kind = RxOtpKind::Steam;
        otp.secret = SecretText::from("JBSWY3DPEHPK3PXP");
        let link = otp.link().unwrap();
        assert!(is_steam_link(&link));
        assert_eq!(RxOtpEdit::split(&link).unwrap().kind, RxOtpKind::Steam);
        assert_eq!(otp_code(&link).unwrap().0.len(), 5);
    }

    #[test]
    fn bad_settings_are_problems() {
        let mut otp = RxOtpEdit::new("", "");
        assert!(otp.problem().is_some());
        otp.secret = SecretText::from("not a secret!");
        assert_eq!(otp.problem(), Some(gettext("The setup key is not valid")));
        otp.secret = SecretText::from("JBSWY3DPEHPK3PXP");
        otp.digits = 4;
        assert!(otp.problem().is_some());
        assert!(RxOtpEdit::removal().problem().is_none());
    }

    #[test]
    fn percent_codes_round_trip() {
        assert_eq!(decode(&encode("a b:c/ü")), "a b:c/ü");
    }
}
