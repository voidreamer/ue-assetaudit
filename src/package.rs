/// Minimal UE4/UE5 .uasset package header parser
/// Reads enough of the binary format to extract asset metadata
/// without requiring an Unreal Engine installation.
///
/// Reference: https://github.com/EpicGames/UnrealEngine (FPackageFileSummary)

use byteorder::{LittleEndian, ReadBytesExt};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

const UE4_MAGIC: u32 = 0x9E2A83C1;

#[derive(Debug)]
pub struct PackageSummary {
    pub magic: u32,
    pub legacy_version: i32,
    pub file_version_ue4: i32,
    pub file_version_ue5: i32,
    pub total_header_size: i32,
    pub package_flags: u32,
    pub name_count: i32,
    pub name_offset: i32,
    pub export_count: i32,
    pub export_offset: i32,
    pub import_count: i32,
    pub import_offset: i32,
}

impl PackageSummary {
    pub fn from_file(path: &Path) -> io::Result<Self> {
        let mut file = std::fs::File::open(path)?;
        Self::read(&mut file)
    }

    pub fn read<R: Read + Seek>(reader: &mut R) -> io::Result<Self> {
        let magic = reader.read_u32::<LittleEndian>()?;
        if magic != UE4_MAGIC {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Not a valid .uasset file (bad magic)",
            ));
        }

        let legacy_version = reader.read_i32::<LittleEndian>()?;

        // Skip legacy UE3 version if present
        let mut file_version_ue4 = 0i32;
        let mut file_version_ue5 = 0i32;

        if legacy_version < -7 {
            // UE5 format
            file_version_ue5 = reader.read_i32::<LittleEndian>()?;
            file_version_ue4 = reader.read_i32::<LittleEndian>()?;
        } else if legacy_version != -4 {
            file_version_ue4 = reader.read_i32::<LittleEndian>()?;
        }

        // Skip licensee version
        let _licensee_version = reader.read_i32::<LittleEndian>()?;

        // Skip custom versions if present
        if legacy_version <= -2 {
            let custom_version_count = reader.read_i32::<LittleEndian>()?;
            // Each custom version: 16 bytes GUID + 4 bytes version
            let skip = custom_version_count as i64 * 20;
            reader.seek(SeekFrom::Current(skip))?;
        }

        let total_header_size = reader.read_i32::<LittleEndian>()?;

        // Skip folder name (FString: length + data)
        let folder_name_len = reader.read_i32::<LittleEndian>()?;
        if folder_name_len > 0 {
            reader.seek(SeekFrom::Current(folder_name_len as i64))?;
        }

        let package_flags = reader.read_u32::<LittleEndian>()?;
        let name_count = reader.read_i32::<LittleEndian>()?;
        let name_offset = reader.read_i32::<LittleEndian>()?;

        // Skip some optional fields based on version
        // Soft object paths, searchable names, etc.
        if file_version_ue4 >= 459 {
            let _soft_object_count = reader.read_i32::<LittleEndian>()?;
            let _soft_object_offset = reader.read_i32::<LittleEndian>()?;
        }

        let export_count = reader.read_i32::<LittleEndian>()?;
        let export_offset = reader.read_i32::<LittleEndian>()?;
        let import_count = reader.read_i32::<LittleEndian>()?;
        let import_offset = reader.read_i32::<LittleEndian>()?;

        Ok(PackageSummary {
            magic,
            legacy_version,
            file_version_ue4,
            file_version_ue5,
            total_header_size,
            package_flags,
            name_count,
            name_offset,
            export_count,
            export_offset,
            import_count,
            import_offset,
        })
    }

    /// Check if this is a UE5 package
    pub fn is_ue5(&self) -> bool {
        self.legacy_version < -7
    }
}
