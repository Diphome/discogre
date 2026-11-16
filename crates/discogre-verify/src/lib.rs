pub mod accuraterip;
pub mod integrity;

#[derive(Debug, Clone)]
pub struct VerifyResult {
    pub track: u32,
    pub status: VerifyStatus,
    pub ar_confidence: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyStatus {
    AccurateRipMatch,
    AccurateRipMismatch,
    NotInDatabase,
    ChecksumOk,
    ChecksumFailed,
}
