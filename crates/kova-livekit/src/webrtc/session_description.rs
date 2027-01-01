use std::{fmt, str::FromStr};

use super::RtcError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdpType {
    Offer,
    PrAnswer,
    Answer,
    Rollback,
}

impl SdpType {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Offer => "offer",
            Self::PrAnswer => "pranswer",
            Self::Answer => "answer",
            Self::Rollback => "rollback",
        }
    }
}

impl fmt::Display for SdpType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

impl FromStr for SdpType {
    type Err = RtcError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        [Self::Offer, Self::PrAnswer, Self::Answer, Self::Rollback]
            .into_iter()
            .find(|kind| kind.name() == name)
            .ok_or_else(|| RtcError::text("unknown kind of description"))
    }
}

#[derive(Clone, Debug)]
pub struct SessionDescription {
    pub(crate) kind: SdpType,
    /// What the browser reads.
    pub(crate) sdp: String,
    /// What the other side reads.
    pub(crate) shown: String,
}

impl SessionDescription {
    pub fn parse(sdp: &str, kind: SdpType) -> Result<Self, RtcError> {
        Ok(Self {
            kind,
            sdp: sdp.to_owned(),
            shown: sdp.to_owned(),
        })
    }

    pub fn sdp_type(&self) -> SdpType {
        self.kind
    }
}

impl fmt::Display for SessionDescription {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.shown)
    }
}
