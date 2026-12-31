//! What an answer of a server that is no good means to a person.

use ecad_plc_link::plc::Trouble;
use opcua::types::{Error, StatusCode};

/// What went wrong with a request as a whole.
pub(crate) fn trouble(status: StatusCode) -> Trouble {
    match status {
        StatusCode::BadTimeout
        | StatusCode::BadRequestTimeout
        | StatusCode::BadConnectionClosed
        | StatusCode::BadConnectionRejected
        | StatusCode::BadCommunicationError
        | StatusCode::BadNotConnected
        | StatusCode::BadServerNotConnected
        | StatusCode::BadSecureChannelClosed
        | StatusCode::BadShutdown
        | StatusCode::BadServerHalted
        | StatusCode::BadNoCommunication => Trouble::GoneAway,
        StatusCode::BadSessionIdInvalid
        | StatusCode::BadSessionClosed
        | StatusCode::BadSessionNotActivated
        | StatusCode::BadSecureChannelIdInvalid => Trouble::ProgramChanged,
        StatusCode::BadUserAccessDenied | StatusCode::BadIdentityTokenRejected | StatusCode::BadIdentityTokenInvalid => Trouble::LoginRefused,
        StatusCode::BadSecurityChecksFailed | StatusCode::BadCertificateUntrusted => Trouble::NotTrustedThere,
        other => Trouble::NotUnderstood(other.to_string()),
    }
}

pub(crate) fn failed(error: Error) -> Trouble {
    trouble(error.status())
}

/// What went wrong with the variable `name`.
pub(crate) fn of_variable(name: &str, status: StatusCode) -> Trouble {
    match status {
        StatusCode::BadNodeIdUnknown => Trouble::NoSuchName(name.to_owned()),
        why => Trouble::Refused { name: name.to_owned(), why: why.to_string() },
    }
}
