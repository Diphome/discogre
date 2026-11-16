pub enum SubtitleFormat {
    VobSub,
    Pgs,
    Srt,
}

#[derive(Debug, thiserror::Error)]
pub enum SubtitleError {
    #[error("échec de l'extraction des sous-titres : {0}")]
    Extraction(String),
    #[error("tesseract non trouvé — installez tesseract >= 5.0 pour l'OCR")]
    TesseractNotFound,
    #[error("langue OCR non disponible : {0}")]
    OcrLanguageMissing(String),
}
