//! Minimal UE4/UE5 .uasset package header parser
//!
//! Reads just enough of the binary format to extract:
//! - Package magic and version
//! - Name table (for asset class identification)
//! - Import/export tables (for dependency analysis)

use byteorder::{LittleEndian, ReadBytesExt};
use std::io::{self, Cursor, Read};
use std::path::Path;

const PACKAGE_MAGIC: u32 = 0x9E2A83C1;

#[derive(Debug)]
pub struct PackageHeader {
    pub magic: u32,
    pub legacy_version: i32,
    pub file_version: i32,
    pub name_count: i32,
    pub name_offset: i32,
    pub export_count: i32,
    pub export_offset: i32,
    pub import_count: i32,
    pub import_offset: i32,
}

#[derive(Debug)]
pub struct PackageInfo {
    pub header: PackageHeader,
    pub names: Vec<String>,
}

impl PackageInfo {
    pub fn from_file(path: &Path) -> io::Result<Self> {
        let data = std::fs::read(path)?;
        let mut cursor = Cursor::new(&data);

        let header = Self::read_header(&mut cursor)?;

        if header.magic != PACKAGE_MAGIC {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "not a valid .uasset file",
            ));
        }

        // Read name table
        let names = if header.name_offset > 0 && header.name_count > 0 {
            Self::read_names(&data, &header)?
        } else {
            Vec::new()
        };

        Ok(Self { header, names })
    }

    fn read_header(cursor: &mut Cursor<&Vec<u8>>) -> io::Result<PackageHeader> {
        let magic = cursor.read_u32::<LittleEndian>()?;
        let legacy_version = cursor.read_i32::<LittleEndian>()?;

        // Skip legacy header depending on version
        if legacy_version < -7 {
            // UE5 format
            let _ = cursor.read_i32::<LittleEndian>()?; // legacy ue3 version
        }

        let file_version = cursor.read_i32::<LittleEndian>()?;

        // Skip to counts (simplified — real parser needs version-specific offsets)
        // Read licensee version
        let _ = cursor.read_i32::<LittleEndian>()?;

        // Skip custom versions
        let custom_version_count = cursor.read_i32::<LittleEndian>()?;
        for _ in 0..custom_version_count.max(0).min(256) {
            let mut _guid = [0u8; 16];
            cursor.read_exact(&mut _guid)?;
            let _ = cursor.read_i32::<LittleEndian>()?;
        }

        // Read header fields
        let _ = cursor.read_i32::<LittleEndian>()?; // total header size
        let mut _folder_name = Vec::new();
        // Read FString (length-prefixed)
        let folder_len = cursor.read_i32::<LittleEndian>()?;
        if folder_len > 0 && folder_len < 1024 {
            let mut buf = vec![0u8; folder_len as usize];
            cursor.read_exact(&mut buf)?;
        }

        let _ = cursor.read_u32::<LittleEndian>()?; // package flags

        let name_count = cursor.read_i32::<LittleEndian>()?;
        let name_offset = cursor.read_i32::<LittleEndian>()?;
        let _ = cursor.read_i32::<LittleEndian>()?; // gatherable text data count
        let _ = cursor.read_i32::<LittleEndian>()?; // gatherable text data offset
        let export_count = cursor.read_i32::<LittleEndian>()?;
        let export_offset = cursor.read_i32::<LittleEndian>()?;
        let import_count = cursor.read_i32::<LittleEndian>()?;
        let import_offset = cursor.read_i32::<LittleEndian>()?;

        Ok(PackageHeader {
            magic,
            legacy_version,
            file_version,
            name_count,
            name_offset,
            export_count,
            export_offset,
            import_count,
            import_offset,
        })
    }

    fn read_names(data: &[u8], header: &PackageHeader) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        let mut cursor = Cursor::new(data);
        cursor.set_position(header.name_offset as u64);

        for _ in 0..header.name_count.min(10000) {
            // Read FString
            let len = cursor.read_i32::<LittleEndian>()?;
            if len <= 0 || len > 4096 {
                break;
            }

            let is_unicode = len < 0;
            let actual_len = if is_unicode { (-len) as usize * 2 } else { len as usize };

            let mut buf = vec![0u8; actual_len];
            cursor.read_exact(&mut buf)?;

            let name = if is_unicode {
                String::from_utf16_lossy(
                    &buf.chunks(2)
                        .map(|c| u16::from_le_bytes([c[0], c.get(1).copied().unwrap_or(0)]))
                        .collect::<Vec<_>>(),
                )
            } else {
                // Trim null terminator
                String::from_utf8_lossy(&buf[..buf.len().saturating_sub(1)]).into_owned()
            };

            // Read hash (case-insensitive hash, 2x u16 in UE4)
            let _ = cursor.read_u16::<LittleEndian>()?;
            let _ = cursor.read_u16::<LittleEndian>()?;

            names.push(name);
        }

        Ok(names)
    }

    /// Try to determine the primary asset class from the name table
    pub fn asset_class(&self) -> Option<&str> {
        // Common UE asset class names that appear in the name table
        let class_names = [
            "Texture2D",
            "StaticMesh",
            "SkeletalMesh",
            "Material",
            "MaterialInstanceConstant",
            "Blueprint",
            "AnimSequence",
            "AnimMontage",
            "SoundWave",
            "SoundCue",
            "ParticleSystem",
            "NiagaraSystem",
            "WidgetBlueprint",
            "DataTable",
            "CurveFloat",
            "World",
        ];

        for name in &self.names {
            for class in &class_names {
                if name == *class {
                    return Some(class);
                }
            }
        }

        None
    }
}
