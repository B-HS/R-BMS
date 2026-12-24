//! What the match server says by a code, in the words of the screens.

use rbms_match::{ErrorCode, NoticeCode};

use super::Refusal;
use crate::text::online::OnlineNoticeText;

/// What an error says.
pub(crate) fn error_text(code: ErrorCode) -> OnlineNoticeText {
    match code {
        ErrorCode::BadTicket => OnlineNoticeText::BadTicket,
        ErrorCode::UpdateNeeded => OnlineNoticeText::UpdateNeeded,
        ErrorCode::DifferentVersion => OnlineNoticeText::DifferentVersion,
        ErrorCode::AlreadyConnected => OnlineNoticeText::AlreadyConnected,
        ErrorCode::NoSuchRoom => OnlineNoticeText::NoSuchRoom,
        ErrorCode::RoomFull => OnlineNoticeText::RoomFull,
        ErrorCode::PutOut => OnlineNoticeText::PutOut,
        ErrorCode::NotTheHost => OnlineNoticeText::NotTheHost,
        ErrorCode::NotNow => OnlineNoticeText::NotNow,
        ErrorCode::TooManyTries => OnlineNoticeText::TooManyTries,
        ErrorCode::ServerFull => OnlineNoticeText::ServerFull,
        ErrorCode::Draining => OnlineNoticeText::Draining,
        ErrorCode::BadMessage | ErrorCode::Other => OnlineNoticeText::NotDone,
    }
}

/// What a notice says, `None` for one this build does not know.
pub(super) fn notice_text(code: NoticeCode) -> Option<OnlineNoticeText> {
    match code {
        NoticeCode::NotEnoughPlayers => Some(OnlineNoticeText::NotEnoughPlayers),
        NoticeCode::ChartsDiffer => Some(OnlineNoticeText::ChartsDiffer),
        NoticeCode::Draining => Some(OnlineNoticeText::Draining),
        NoticeCode::NothingInCommon => Some(OnlineNoticeText::NothingInCommon),
        NoticeCode::Other => None,
    }
}

/// Why the player is not connected.
pub(crate) fn refusal_text(refusal: Refusal) -> OnlineNoticeText {
    match refusal {
        Refusal::SignIn => OnlineNoticeText::SignIn,
        Refusal::NoServer => OnlineNoticeText::NoServer,
        Refusal::Unreachable => OnlineNoticeText::Unreachable,
        Refusal::Said(code) => error_text(code),
    }
}
