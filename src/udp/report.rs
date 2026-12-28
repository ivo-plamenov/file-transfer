use super::codec::{Reader, Writer};
use crate::hashing::{FileHashes, DIGEST_LEN, MD5_LEN, SHA1_LEN};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Report {
    pub ok: bool,
    pub unique: u32,
    pub duplicates: u32,
    pub out_of_order: u32,
    pub max_distance: u32,
    pub corrupt: u32,
    pub bytes: u64,
    pub rcvbuf: u32,
    pub hashes: FileHashes,
}

impl Report {
    pub(crate) fn write(&self, w: &mut Writer) {
        w.u8(self.ok as u8)
            .u32(self.unique)
            .u32(self.duplicates)
            .u32(self.out_of_order)
            .u32(self.max_distance)
            .u32(self.corrupt)
            .u64(self.bytes)
            .u32(self.rcvbuf)
            .bytes(&self.hashes.sha256)
            .bytes(&self.hashes.md5)
            .bytes(&self.hashes.sha1);
    }

    pub(crate) fn read(r: &mut Reader) -> Option<Report> {
        Some(Report {
            ok: r.u8()? == 1,
            unique: r.u32()?,
            duplicates: r.u32()?,
            out_of_order: r.u32()?,
            max_distance: r.u32()?,
            corrupt: r.u32()?,
            bytes: r.u64()?,
            rcvbuf: r.u32()?,
            hashes: FileHashes {
                sha256: r.array::<DIGEST_LEN>()?,
                md5: r.array::<MD5_LEN>()?,
                sha1: r.array::<SHA1_LEN>()?,
            },
        })
    }
}
