//! Code pages of Linux and Android for the mask lists (plan E, R1): none
//! besides UTF-8, UTF-16 and Windows-1252, which every system reads. Text in
//! a Windows ANSI or OEM code page from a remote Windows device is masked
//! there by that device's se, which knows its code pages.
use crate::masks::core::encodings::Codepage;

pub(crate) fn system_codepages() -> Vec<Codepage> {
    Vec::new()
}
