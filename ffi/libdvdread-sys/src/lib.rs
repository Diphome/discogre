//! Déclarations manuelles du sous-ensemble de libdvdread utilisé par discogre.
//! Signatures issues de `dvdread/dvd_reader.h` (libdvdread >= 6.1).
#![allow(non_camel_case_types)]

use std::ffi::{c_char, c_int, c_uchar, c_uint, c_void};

/// Lecteur DVD opaque.
#[repr(C)]
pub struct dvd_reader_t {
    _private: [u8; 0],
}

/// Fichier DVD opaque.
#[repr(C)]
pub struct dvd_file_t {
    _private: [u8; 0],
}

pub type dvd_read_domain_t = c_int;
/// `VIDEO_TS.IFO` ou `VTS_XX_0.IFO`.
pub const DVD_READ_INFO_FILE: dvd_read_domain_t = 0;
/// `VIDEO_TS.BUP` ou `VTS_XX_0.BUP`.
pub const DVD_READ_INFO_BACKUP_FILE: dvd_read_domain_t = 1;

/// Taille d'un bloc logique DVD.
pub const DVD_VIDEO_LB_LEN: usize = 2048;

unsafe extern "C" {
    pub fn DVDOpen(path: *const c_char) -> *mut dvd_reader_t;
    pub fn DVDClose(dvd: *mut dvd_reader_t);
    pub fn DVDOpenFile(
        dvd: *mut dvd_reader_t,
        titlenum: c_int,
        domain: dvd_read_domain_t,
    ) -> *mut dvd_file_t;
    pub fn DVDCloseFile(file: *mut dvd_file_t);
    /// Taille du fichier en blocs de 2048 octets, -1 en cas d'erreur.
    pub fn DVDFileSize(file: *mut dvd_file_t) -> isize;
    pub fn DVDFileSeek(file: *mut dvd_file_t, offset: i32) -> i32;
    pub fn DVDReadBytes(file: *mut dvd_file_t, data: *mut c_void, size: usize) -> isize;
    pub fn DVDUDFVolumeInfo(
        dvd: *mut dvd_reader_t,
        volid: *mut c_char,
        volid_size: c_uint,
        volsetid: *mut c_uchar,
        volsetid_size: c_uint,
    ) -> c_int;
}
