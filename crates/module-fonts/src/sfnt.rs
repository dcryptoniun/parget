//! Pure-Rust OpenType / TrueType (`sfnt` and `ttcf`) binary inspector, identity cloner,
//! vertical line-metric normalizer, and authenticity verifier.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Errors raised during TrueType parsing, validation, or identity rewriting.
#[derive(Debug, Error)]
pub enum FontError {
    /// Underlying filesystem error.
    #[error("I/O error for '{path}': {source}")]
    Io {
        /// Path associated with the failure.
        path: String,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },
    /// Unsupported extension or non-TrueType container format.
    #[error("{0}")]
    UnsupportedFormat(String),
    /// Malformed or truncated binary table structure.
    #[error("Malformed TrueType font data: {0}")]
    Malformed(String),
    /// Missing mandatory OpenType table.
    #[error("Missing required OpenType table '{0}'")]
    MissingTable(&'static str),
}

/// Convenience result alias for font operations.
pub type FontResult<T> = std::result::Result<T, FontError>;

/// Single decoded OpenType `name` table record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameRecord {
    /// OpenType `nameID` (e.g., 1=Family, 2=Subfamily, 4=Full, 6=PostScript, 8=Manufacturer).
    pub name_id: u16,
    /// OpenType `platformID` (0=Unicode, 1=Macintosh, 3=Windows).
    pub platform_id: u16,
    /// Platform-specific `encodingID`.
    pub encoding_id: u16,
    /// Platform-specific `languageID`.
    pub language_id: u16,
    /// Decoded Unicode text value.
    pub value: String,
}

/// Complete parsed metadata for a static or variable TrueType (`.ttf`) font.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FontMetadata {
    /// Source file path (empty when parsed from in-memory bytes).
    pub path: PathBuf,
    /// Preferred display family name (`nameID` 16 or 1).
    pub family_name: String,
    /// Typographic subfamily / style name (`nameID` 17 or 2).
    pub subfamily_name: String,
    /// Full font name (`nameID` 4).
    pub full_name: String,
    /// PostScript name (`nameID` 6).
    pub postscript_name: String,
    /// Manufacturer / foundry string (`nameID` 8).
    pub manufacturer: String,
    /// `OS/2.usWeightClass` (typically 100..=900).
    pub weight_class: u16,
    /// `OS/2.usWidthClass` (typically 1..=9).
    pub width_class: u16,
    /// True if italic/oblique per `OS/2.fsSelection`, `head.macStyle`, or `post.italicAngle`.
    pub is_italic: bool,
    /// True if bold per `OS/2.fsSelection`, `head.macStyle`, or `weight_class >= 650`.
    pub is_bold: bool,
    /// True if font contains an `fvar` variable axes table.
    pub is_variable: bool,
    /// Design units per em (`head.unitsPerEm`).
    pub units_per_em: u16,
    /// Total glyph count (`maxp.numGlyphs`).
    pub num_glyphs: u16,
    /// Count of mapped Unicode codepoints discovered in `cmap`.
    pub cmap_codepoints: u32,
    /// `OS/2.sTypoAscender`.
    pub s_typo_ascender: Option<i16>,
    /// `OS/2.sTypoDescender`.
    pub s_typo_descender: Option<i16>,
    /// `OS/2.sTypoLineGap`.
    pub s_typo_line_gap: Option<i16>,
    /// `OS/2.usWinAscent`.
    pub us_win_ascent: Option<u16>,
    /// `OS/2.usWinDescent`.
    pub us_win_descent: Option<u16>,
    /// `hhea.ascent`.
    pub hhea_ascent: Option<i16>,
    /// `hhea.descent`.
    pub hhea_descent: Option<i16>,
    /// `hhea.lineGap`.
    pub hhea_line_gap: Option<i16>,
    /// True when the font contains a `STAT` table.
    pub has_stat: bool,
    /// True when the font contains a `DSIG` digital signature table.
    pub has_dsig: bool,
    /// True when the font contains TrueType outlines (`glyf`).
    pub has_glyf: bool,
    /// Total byte length of the source file/buffer.
    pub file_size_bytes: u64,
}

/// Donor system font identity extracted from a target Windows font (e.g., `segoeui.ttf`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FontIdentity {
    /// `head.macStyle`.
    pub mac_style: u16,
    /// `head.unitsPerEm`.
    pub units_per_em: u16,
    /// `OS/2.version`.
    pub os2_version: u16,
    /// `OS/2.usWeightClass`.
    pub os2_weight: u16,
    /// `OS/2.usWidthClass`.
    pub os2_width: u16,
    /// `OS/2.fsSelection`.
    pub os2_fs_selection: u16,
    /// 10-byte `OS/2.panose` classification descriptor.
    pub os2_panose: Option<[u8; 10]>,
    /// Raw Fixed 16.16 `post.italicAngle`.
    pub post_italic_angle_raw: i32,
    /// Decoded `name` records to transplant.
    pub name_records: Vec<NameRecord>,
    /// `OS/2.sTypoAscender`.
    pub s_typo_ascender: Option<i16>,
    /// `OS/2.sTypoDescender`.
    pub s_typo_descender: Option<i16>,
    /// `OS/2.sTypoLineGap`.
    pub s_typo_line_gap: Option<i16>,
    /// `OS/2.usWinAscent`.
    pub us_win_ascent: Option<u16>,
    /// `OS/2.usWinDescent`.
    pub us_win_descent: Option<u16>,
    /// `OS/2.usLowerOpticalPointSize` (version >= 5).
    pub us_lower_optical_point_size: Option<u16>,
    /// `OS/2.usUpperOpticalPointSize` (version >= 5).
    pub us_upper_optical_point_size: Option<u16>,
    /// `hhea.ascent`.
    pub hhea_ascent: Option<i16>,
    /// `hhea.descent`.
    pub hhea_descent: Option<i16>,
    /// `hhea.lineGap`.
    pub hhea_line_gap: Option<i16>,
}

/// Header summary of a TrueType Collection (`.ttc`) archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TtcHeader {
    /// Major version (1 or 2).
    pub major_version: u16,
    /// Minor version.
    pub minor_version: u16,
    /// Number of embedded `sfnt` font faces.
    pub num_fonts: u32,
    /// Byte offsets to each embedded `sfnt` offset table.
    pub table_directory_offsets: Vec<u32>,
}

/// Reference expectations used to verify whether a font file is an authentic original.
#[derive(Debug, Clone, Default)]
pub struct AuthenticitySpec {
    /// Expected family name (case-insensitive substring/equality check).
    pub family_label: Option<String>,
    /// Acceptable manufacturer substrings (case-insensitive).
    pub manufacturers: Vec<String>,
    /// Expected italic flag.
    pub is_italic: Option<bool>,
    /// Expected `OS/2.usWeightClass` (allowed tolerance: +/-100).
    pub weight_class: Option<u16>,
    /// Expected glyph count (allowed tolerance: +/-20%).
    pub glyph_count: Option<u16>,
    /// Minimum glyph count floor.
    pub min_glyph_count: Option<u16>,
}

impl AuthenticitySpec {
    /// Constructs an authenticity spec from a known-good reference font file's metadata.
    #[must_use]
    pub fn from_metadata(meta: &FontMetadata) -> Self {
        let manufacturers = if meta.manufacturer.trim().is_empty() {
            Vec::new()
        } else {
            vec![meta.manufacturer.clone()]
        };
        Self {
            family_label: Some(meta.family_name.clone()),
            manufacturers,
            is_italic: Some(meta.is_italic),
            weight_class: Some(meta.weight_class),
            glyph_count: Some(meta.num_glyphs),
            min_glyph_count: None,
        }
    }
}

/// Internal parsed view of an `sfnt` file's raw table directory and slices.
struct SfntTables<'a> {
    sfnt_version: u32,
    tables: BTreeMap<[u8; 4], &'a [u8]>,
}

fn read_u16_be(data: &[u8], offset: usize) -> FontResult<u16> {
    let slice = data
        .get(offset..offset + 2)
        .ok_or_else(|| FontError::Malformed(format!("unexpected EOF reading u16 at {offset}")))?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_i16_be(data: &[u8], offset: usize) -> FontResult<i16> {
    Ok(read_u16_be(data, offset)? as i16)
}

fn read_u32_be(data: &[u8], offset: usize) -> FontResult<u32> {
    let slice = data
        .get(offset..offset + 4)
        .ok_or_else(|| FontError::Malformed(format!("unexpected EOF reading u32 at {offset}")))?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32_be(data: &[u8], offset: usize) -> FontResult<i32> {
    Ok(read_u32_be(data, offset)? as i32)
}

fn write_u16_be(buf: &mut [u8], offset: usize, value: u16) -> FontResult<()> {
    let dst = buf
        .get_mut(offset..offset + 2)
        .ok_or_else(|| FontError::Malformed(format!("out of bounds writing u16 at {offset}")))?;
    dst.copy_from_slice(&value.to_be_bytes());
    Ok(())
}

fn write_i16_be(buf: &mut [u8], offset: usize, value: i16) -> FontResult<()> {
    write_u16_be(buf, offset, value as u16)
}

fn write_u32_be(buf: &mut [u8], offset: usize, value: u32) -> FontResult<()> {
    let dst = buf
        .get_mut(offset..offset + 4)
        .ok_or_else(|| FontError::Malformed(format!("out of bounds writing u32 at {offset}")))?;
    dst.copy_from_slice(&value.to_be_bytes());
    Ok(())
}

fn write_i32_be(buf: &mut [u8], offset: usize, value: i32) -> FontResult<()> {
    write_u32_be(buf, offset, value as u32)
}

/// Computes the OpenType 32-bit big-endian table checksum.
fn calc_table_checksum(data: &[u8]) -> u32 {
    let mut sum: u32 = 0;
    let (chunks, rem) = data.as_chunks::<4>();
    for chunk in chunks {
        sum = sum.wrapping_add(u32::from_be_bytes(*chunk));
    }
    if !rem.is_empty() {
        let mut last = [0u8; 4];
        last[..rem.len()].copy_from_slice(rem);
        sum = sum.wrapping_add(u32::from_be_bytes(last));
    }
    sum
}

fn parse_sfnt_tables(bytes: &[u8]) -> FontResult<SfntTables<'_>> {
    if bytes.len() < 12 {
        return Err(FontError::Malformed("file smaller than sfnt header".into()));
    }
    let sfnt_version = read_u32_be(bytes, 0)?;
    match sfnt_version {
        0x0001_0000 | 0x7472_7565 => {} // TrueType / Apple 'true'
        0x4F54_544F => {
            return Err(FontError::UnsupportedFormat(
                "Only TrueType (.ttf) fonts with 'glyf' outlines are supported. CFF/OTF fonts must be converted to .ttf first.".into(),
            ));
        }
        0x7474_6366 => {
            return Err(FontError::UnsupportedFormat(
                "Expected a single TrueType (.ttf) file, not a TrueType Collection (.ttc).".into(),
            ));
        }
        other => {
            return Err(FontError::UnsupportedFormat(format!(
                "Unrecognized font header signature 0x{other:08X}; expected a valid .ttf file."
            )));
        }
    }

    let num_tables = usize::from(read_u16_be(bytes, 4)?);
    if num_tables == 0 {
        return Err(FontError::Malformed("font declares zero tables".into()));
    }
    let dir_end = 12usize
        .checked_add(
            num_tables
                .checked_mul(16)
                .ok_or_else(|| FontError::Malformed("table directory size overflow".into()))?,
        )
        .ok_or_else(|| FontError::Malformed("table directory end overflow".into()))?;
    if bytes.len() < dir_end {
        return Err(FontError::Malformed("truncated table directory".into()));
    }

    let mut tables = BTreeMap::new();
    for i in 0..num_tables {
        let entry = 12 + i * 16;
        let tag_slice = &bytes[entry..entry + 4];
        let tag = [tag_slice[0], tag_slice[1], tag_slice[2], tag_slice[3]];
        let offset = read_u32_be(bytes, entry + 8)? as usize;
        let length = read_u32_be(bytes, entry + 12)? as usize;
        let end = offset
            .checked_add(length)
            .ok_or_else(|| FontError::Malformed("table slice overflow".into()))?;
        if end > bytes.len() {
            return Err(FontError::Malformed(format!(
                "table '{}' exceeds file length ({end} > {})",
                String::from_utf8_lossy(&tag),
                bytes.len()
            )));
        }
        tables.insert(tag, &bytes[offset..end]);
    }

    Ok(SfntTables {
        sfnt_version,
        tables,
    })
}

fn decode_name_bytes(platform_id: u16, encoding_id: u16, raw: &[u8]) -> Option<String> {
    match (platform_id, encoding_id) {
        // Unicode or Windows UTF-16BE encodings
        (0, _) | (3, 0) | (3, 1) | (3, 10) => {
            if !raw.len().is_multiple_of(2) {
                return None;
            }
            let units: Vec<u16> = raw
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_be_bytes(*c))
                .collect();
            String::from_utf16(&units).ok()
        }
        // Macintosh Roman / Latin-1 single-byte fallback
        (1, 0) => Some(raw.iter().map(|&b| char::from(b)).collect()),
        _ => String::from_utf8(raw.to_vec()).ok(),
    }
}

fn parse_name_table(data: &[u8]) -> FontResult<Vec<NameRecord>> {
    if data.len() < 6 {
        return Err(FontError::Malformed("truncated name table header".into()));
    }
    let _format = read_u16_be(data, 0)?;
    let count = usize::from(read_u16_be(data, 2)?);
    let string_offset = usize::from(read_u16_be(data, 4)?);
    if string_offset > data.len() {
        return Err(FontError::Malformed("name table stringOffset OOB".into()));
    }

    let mut records = Vec::with_capacity(count);
    for i in 0..count {
        let base = 6 + i * 12;
        if base + 12 > data.len() {
            break;
        }
        let platform_id = read_u16_be(data, base)?;
        let encoding_id = read_u16_be(data, base + 2)?;
        let language_id = read_u16_be(data, base + 4)?;
        let name_id = read_u16_be(data, base + 6)?;
        let length = usize::from(read_u16_be(data, base + 8)?);
        let offset = usize::from(read_u16_be(data, base + 10)?);
        let abs_start = string_offset.saturating_add(offset);
        let abs_end = abs_start.saturating_add(length);
        if abs_end > data.len() {
            continue;
        }
        if let Some(value) = decode_name_bytes(platform_id, encoding_id, &data[abs_start..abs_end])
        {
            records.push(NameRecord {
                name_id,
                platform_id,
                encoding_id,
                language_id,
                value,
            });
        }
    }
    Ok(records)
}

fn encode_name_value(platform_id: u16, encoding_id: u16, value: &str) -> Vec<u8> {
    match (platform_id, encoding_id) {
        (0, _) | (3, 0) | (3, 1) | (3, 10) => {
            let mut out = Vec::with_capacity(value.len() * 2);
            for unit in value.encode_utf16() {
                out.extend_from_slice(&unit.to_be_bytes());
            }
            out
        }
        (1, 0) => value
            .chars()
            .map(|c| {
                let cp = c as u32;
                if cp <= 0xFF { cp as u8 } else { b'?' }
            })
            .collect(),
        _ => value.as_bytes().to_vec(),
    }
}

fn build_name_table(records: &[NameRecord]) -> FontResult<Vec<u8>> {
    // OpenType requires NameRecords sorted by (platformID, encodingID, languageID, nameID).
    let mut sorted = records.to_vec();
    sorted.sort_by_key(|r| (r.platform_id, r.encoding_id, r.language_id, r.name_id));
    // Deduplicate identical keys, keeping the last entry.
    sorted.dedup_by(|a, b| {
        a.platform_id == b.platform_id
            && a.encoding_id == b.encoding_id
            && a.language_id == b.language_id
            && a.name_id == b.name_id
    });

    let count = u16::try_from(sorted.len())
        .map_err(|_| FontError::Malformed("name table has more than 65535 records".into()))?;
    let string_offset = 6usize + sorted.len() * 12;
    let mut out = Vec::with_capacity(string_offset + 512);
    out.extend_from_slice(&0u16.to_be_bytes()); // format 0
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(&(string_offset as u16).to_be_bytes());

    let mut string_data = Vec::new();
    let mut offsets: BTreeMap<Vec<u8>, u16> = BTreeMap::new();
    for rec in &sorted {
        let encoded = encode_name_value(rec.platform_id, rec.encoding_id, &rec.value);
        let len = u16::try_from(encoded.len())
            .map_err(|_| FontError::Malformed("name record string exceeds 65535 bytes".into()))?;
        let off = if let Some(&existing) = offsets.get(&encoded) {
            existing
        } else {
            let cur = u16::try_from(string_data.len()).map_err(|_| {
                FontError::Malformed("name table string storage exceeds 65535 bytes".into())
            })?;
            string_data.extend_from_slice(&encoded);
            offsets.insert(encoded, cur);
            cur
        };

        out.extend_from_slice(&rec.platform_id.to_be_bytes());
        out.extend_from_slice(&rec.encoding_id.to_be_bytes());
        out.extend_from_slice(&rec.language_id.to_be_bytes());
        out.extend_from_slice(&rec.name_id.to_be_bytes());
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&off.to_be_bytes());
    }
    out.extend_from_slice(&string_data);
    Ok(out)
}

fn pick_best_name(records: &[NameRecord], name_id: u16) -> Option<String> {
    // Prefer Windows English (3,1,0x0409), then any Windows, then Unicode, then Mac.
    let best = records
        .iter()
        .filter(|r| r.name_id == name_id && !r.value.trim().is_empty())
        .min_by_key(|r| match (r.platform_id, r.language_id) {
            (3, 0x0409) => 0,
            (3, _) => 1,
            (0, _) => 2,
            (1, 0) => 3,
            _ => 4,
        });
    best.map(|r| r.value.trim().to_string())
}

fn count_cmap_codepoints(data: &[u8]) -> u32 {
    if data.len() < 4 {
        return 0;
    }
    let Ok(num_tables) = read_u16_be(data, 2) else {
        return 0;
    };
    let mut best_count: u32 = 0;
    for i in 0..usize::from(num_tables) {
        let base = 4 + i * 8;
        if base + 8 > data.len() {
            break;
        }
        let Ok(sub_offset) = read_u32_be(data, base + 4) else {
            continue;
        };
        let off = sub_offset as usize;
        if off + 4 > data.len() {
            continue;
        }
        let Ok(format) = read_u16_be(data, off) else {
            continue;
        };
        let count = match format {
            4 => count_cmap_format4(&data[off..]),
            12 => count_cmap_format12(&data[off..]),
            _ => 0,
        };
        if count > best_count {
            best_count = count;
        }
    }
    best_count
}

fn count_cmap_format4(sub: &[u8]) -> u32 {
    if sub.len() < 16 {
        return 0;
    }
    let Ok(seg_count_x2) = read_u16_be(sub, 6) else {
        return 0;
    };
    let seg_count = usize::from(seg_count_x2 / 2);
    let end_codes_off = 14;
    let start_codes_off = end_codes_off + seg_count * 2 + 2;
    if start_codes_off + seg_count * 2 > sub.len() {
        return 0;
    }
    let mut total: u32 = 0;
    for i in 0..seg_count {
        let Ok(end_c) = read_u16_be(sub, end_codes_off + i * 2) else {
            break;
        };
        let Ok(start_c) = read_u16_be(sub, start_codes_off + i * 2) else {
            break;
        };
        if start_c == 0xFFFF && end_c == 0xFFFF {
            continue;
        }
        if end_c >= start_c {
            total = total.saturating_add(u32::from(end_c - start_c) + 1);
        }
    }
    total
}

fn count_cmap_format12(sub: &[u8]) -> u32 {
    if sub.len() < 16 {
        return 0;
    }
    let Ok(num_groups) = read_u32_be(sub, 12) else {
        return 0;
    };
    let mut total: u32 = 0;
    for i in 0..(num_groups as usize) {
        let base = 16 + i * 12;
        if base + 12 > sub.len() {
            break;
        }
        let Ok(start_c) = read_u32_be(sub, base) else {
            break;
        };
        let Ok(end_c) = read_u32_be(sub, base + 4) else {
            break;
        };
        if end_c >= start_c {
            total = total.saturating_add(end_c - start_c + 1);
        }
    }
    total
}

/// Inspects a TrueType (`.ttf`) font file on disk and extracts its metadata.
pub fn inspect_font(path: &Path) -> FontResult<FontMetadata> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "ttf" {
        return Err(FontError::UnsupportedFormat(
            "Only TrueType (.ttf) fonts can be used as system fonts. Please select a .ttf font file."
                .into(),
        ));
    }
    let bytes = fs::read(path).map_err(|source| FontError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let mut meta = inspect_font_bytes(&bytes)?;
    meta.path = path.to_path_buf();
    Ok(meta)
}

/// Inspects a TrueType (`.ttf`) font directly from in-memory bytes.
pub fn inspect_font_bytes(bytes: &[u8]) -> FontResult<FontMetadata> {
    let sfnt = parse_sfnt_tables(bytes)?;
    let head = sfnt
        .tables
        .get(b"head")
        .ok_or(FontError::MissingTable("head"))?;
    let units_per_em = read_u16_be(head, 18)?;
    let mac_style = read_u16_be(head, 44)?;

    let num_glyphs = sfnt
        .tables
        .get(b"maxp")
        .and_then(|t| read_u16_be(t, 4).ok())
        .unwrap_or(0);

    let (
        weight_class,
        width_class,
        fs_selection,
        s_typo_ascender,
        s_typo_descender,
        s_typo_line_gap,
        us_win_ascent,
        us_win_descent,
    ) = if let Some(os2) = sfnt.tables.get(b"OS/2") {
        let weight = read_u16_be(os2, 4).unwrap_or(400);
        let width = read_u16_be(os2, 6).unwrap_or(5);
        let fs = read_u16_be(os2, 62).unwrap_or(0);
        let ta = if os2.len() >= 70 {
            read_i16_be(os2, 68).ok()
        } else {
            None
        };
        let td = if os2.len() >= 72 {
            read_i16_be(os2, 70).ok()
        } else {
            None
        };
        let tlg = if os2.len() >= 74 {
            read_i16_be(os2, 72).ok()
        } else {
            None
        };
        let wa = if os2.len() >= 76 {
            read_u16_be(os2, 74).ok()
        } else {
            None
        };
        let wd = if os2.len() >= 78 {
            read_u16_be(os2, 76).ok()
        } else {
            None
        };
        (weight, width, fs, ta, td, tlg, wa, wd)
    } else {
        (400, 5, 0, None, None, None, None, None)
    };

    let (hhea_ascent, hhea_descent, hhea_line_gap) = if let Some(hhea) = sfnt.tables.get(b"hhea") {
        (
            read_i16_be(hhea, 4).ok(),
            read_i16_be(hhea, 6).ok(),
            read_i16_be(hhea, 8).ok(),
        )
    } else {
        (None, None, None)
    };

    let italic_angle_raw = sfnt
        .tables
        .get(b"post")
        .and_then(|t| read_i32_be(t, 4).ok())
        .unwrap_or(0);

    let names = sfnt
        .tables
        .get(b"name")
        .map(|t| parse_name_table(t))
        .transpose()?
        .unwrap_or_default();

    let family_name = pick_best_name(&names, 16)
        .or_else(|| pick_best_name(&names, 1))
        .unwrap_or_else(|| "Unknown".to_string());
    let subfamily_name = pick_best_name(&names, 17)
        .or_else(|| pick_best_name(&names, 2))
        .unwrap_or_else(|| "Regular".to_string());
    let full_name =
        pick_best_name(&names, 4).unwrap_or_else(|| format!("{family_name} {subfamily_name}"));
    let postscript_name = pick_best_name(&names, 6).unwrap_or_else(|| full_name.replace(' ', ""));
    let manufacturer = pick_best_name(&names, 8).unwrap_or_default();

    let is_italic =
        (fs_selection & 0x0001) != 0 || (mac_style & 0x0002) != 0 || italic_angle_raw != 0;
    let is_bold = (fs_selection & 0x0020) != 0 || (mac_style & 0x0001) != 0 || weight_class >= 650;

    let cmap_codepoints = sfnt
        .tables
        .get(b"cmap")
        .map(|t| count_cmap_codepoints(t))
        .unwrap_or(0);

    Ok(FontMetadata {
        path: PathBuf::new(),
        family_name,
        subfamily_name,
        full_name,
        postscript_name,
        manufacturer,
        weight_class,
        width_class,
        is_italic,
        is_bold,
        is_variable: sfnt.tables.contains_key(b"fvar"),
        units_per_em,
        num_glyphs,
        cmap_codepoints,
        s_typo_ascender,
        s_typo_descender,
        s_typo_line_gap,
        us_win_ascent,
        us_win_descent,
        hhea_ascent,
        hhea_descent,
        hhea_line_gap,
        has_stat: sfnt.tables.contains_key(b"STAT"),
        has_dsig: sfnt.tables.contains_key(b"DSIG"),
        has_glyf: sfnt.tables.contains_key(b"glyf"),
        file_size_bytes: bytes.len() as u64,
    })
}

/// Reads the identity table bundle from a donor Windows system font file.
pub fn read_font_identity(donor_path: &Path) -> FontResult<FontIdentity> {
    let bytes = fs::read(donor_path).map_err(|source| FontError::Io {
        path: donor_path.display().to_string(),
        source,
    })?;
    read_font_identity_bytes(&bytes)
}

/// Reads the identity table bundle from raw donor TrueType bytes.
pub fn read_font_identity_bytes(bytes: &[u8]) -> FontResult<FontIdentity> {
    let sfnt = parse_sfnt_tables(bytes)?;
    let head = sfnt
        .tables
        .get(b"head")
        .ok_or(FontError::MissingTable("head"))?;
    let os2 = sfnt
        .tables
        .get(b"OS/2")
        .ok_or(FontError::MissingTable("OS/2"))?;
    let name = sfnt
        .tables
        .get(b"name")
        .ok_or(FontError::MissingTable("name"))?;

    let units_per_em = read_u16_be(head, 18)?;
    let mac_style = read_u16_be(head, 44)?;

    let os2_version = read_u16_be(os2, 0)?;
    let os2_weight = read_u16_be(os2, 4)?;
    let os2_width = read_u16_be(os2, 6)?;
    let os2_panose = if os2.len() >= 42 {
        let mut p = [0u8; 10];
        p.copy_from_slice(&os2[32..42]);
        Some(p)
    } else {
        None
    };
    let os2_fs_selection = read_u16_be(os2, 62)?;
    let s_typo_ascender = (os2.len() >= 70)
        .then(|| read_i16_be(os2, 68).ok())
        .flatten();
    let s_typo_descender = (os2.len() >= 72)
        .then(|| read_i16_be(os2, 70).ok())
        .flatten();
    let s_typo_line_gap = (os2.len() >= 74)
        .then(|| read_i16_be(os2, 72).ok())
        .flatten();
    let us_win_ascent = (os2.len() >= 76)
        .then(|| read_u16_be(os2, 74).ok())
        .flatten();
    let us_win_descent = (os2.len() >= 78)
        .then(|| read_u16_be(os2, 76).ok())
        .flatten();
    let us_lower_optical_point_size = (os2_version >= 5 && os2.len() >= 98)
        .then(|| read_u16_be(os2, 96).ok())
        .flatten();
    let us_upper_optical_point_size = (os2_version >= 5 && os2.len() >= 100)
        .then(|| read_u16_be(os2, 98).ok())
        .flatten();

    let (hhea_ascent, hhea_descent, hhea_line_gap) = if let Some(hhea) = sfnt.tables.get(b"hhea") {
        (
            read_i16_be(hhea, 4).ok(),
            read_i16_be(hhea, 6).ok(),
            read_i16_be(hhea, 8).ok(),
        )
    } else {
        (None, None, None)
    };

    let post_italic_angle_raw = sfnt
        .tables
        .get(b"post")
        .and_then(|t| read_i32_be(t, 4).ok())
        .unwrap_or(0);

    let name_records = parse_name_table(name)?;

    Ok(FontIdentity {
        mac_style,
        units_per_em,
        os2_version,
        os2_weight,
        os2_width,
        os2_fs_selection,
        os2_panose,
        post_italic_angle_raw,
        name_records,
        s_typo_ascender,
        s_typo_descender,
        s_typo_line_gap,
        us_win_ascent,
        us_win_descent,
        us_lower_optical_point_size,
        us_upper_optical_point_size,
        hhea_ascent,
        hhea_descent,
        hhea_line_gap,
    })
}

fn os2_min_size(version: u16) -> usize {
    match version {
        0 => 78,
        1 => 86,
        2..=4 => 96,
        _ => 100,
    }
}

fn scale_i16(value: i16, scale: f64) -> i16 {
    (f64::from(value) * scale)
        .round()
        .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
}

fn scale_u16(value: u16, scale: f64) -> u16 {
    (f64::from(value) * scale)
        .round()
        .clamp(0.0, f64::from(u16::MAX)) as u16
}

fn sfnt_header_params(num_tables: u16) -> (u16, u16, u16) {
    let mut entry_selector = 0u16;
    let mut max_pow2 = 1u16;
    while max_pow2.saturating_mul(2) <= num_tables {
        max_pow2 *= 2;
        entry_selector += 1;
    }
    let search_range = max_pow2.saturating_mul(16);
    let range_shift = num_tables.saturating_mul(16).saturating_sub(search_range);
    (search_range, entry_selector, range_shift)
}

fn serialize_sfnt(sfnt_version: u32, tables: &BTreeMap<[u8; 4], Vec<u8>>) -> FontResult<Vec<u8>> {
    let num_tables = u16::try_from(tables.len())
        .map_err(|_| FontError::Malformed("too many sfnt tables".into()))?;
    let (search_range, entry_selector, range_shift) = sfnt_header_params(num_tables);

    let header_size = 12usize + tables.len() * 16;
    let mut total_size = header_size;
    for data in tables.values() {
        let padded = (data.len() + 3) & !3;
        total_size = total_size
            .checked_add(padded)
            .ok_or_else(|| FontError::Malformed("serialized font size overflow".into()))?;
    }

    let mut out = vec![0u8; total_size];
    write_u32_be(&mut out, 0, sfnt_version)?;
    write_u16_be(&mut out, 4, num_tables)?;
    write_u16_be(&mut out, 6, search_range)?;
    write_u16_be(&mut out, 8, entry_selector)?;
    write_u16_be(&mut out, 10, range_shift)?;

    let mut cursor = header_size;
    let mut head_file_offset: Option<usize> = None;

    for (idx, (tag, data)) in tables.iter().enumerate() {
        let dir_off = 12 + idx * 16;
        let mut table_bytes = data.clone();
        if tag == b"head" && table_bytes.len() >= 12 {
            // Must zero checkSumAdjustment before computing checksums.
            write_u32_be(&mut table_bytes, 8, 0)?;
            head_file_offset = Some(cursor);
        }
        let checksum = calc_table_checksum(&table_bytes);
        out[dir_off..dir_off + 4].copy_from_slice(tag);
        write_u32_be(&mut out, dir_off + 4, checksum)?;
        write_u32_be(&mut out, dir_off + 8, cursor as u32)?;
        write_u32_be(&mut out, dir_off + 12, table_bytes.len() as u32)?;

        out[cursor..cursor + table_bytes.len()].copy_from_slice(&table_bytes);
        cursor += (table_bytes.len() + 3) & !3;
    }

    // Populate global head.checkSumAdjustment = 0xB1B0AFBA - sum(entire font).
    if let Some(head_off) = head_file_offset {
        let whole_checksum = calc_table_checksum(&out);
        let adjustment = 0xB1B0_AFBAu32.wrapping_sub(whole_checksum);
        write_u32_be(&mut out, head_off + 8, adjustment)?;
    }

    Ok(out)
}

/// Applies a donor [`FontIdentity`] to raw TrueType source bytes, returning a valid
/// identity-cloned `.ttf` binary ready for Windows system font replacement.
pub fn apply_identity_bytes(
    source_bytes: &[u8],
    identity: &FontIdentity,
    normalize_metrics: bool,
) -> FontResult<Vec<u8>> {
    let sfnt = parse_sfnt_tables(source_bytes)?;
    let has_fvar = sfnt.tables.contains_key(b"fvar");

    let mut owned: BTreeMap<[u8; 4], Vec<u8>> = sfnt
        .tables
        .iter()
        .map(|(&tag, &slice)| (tag, slice.to_vec()))
        .collect();

    // Remove digital signatures (invalidated by editing) and static STAT table.
    owned.remove(b"DSIG");
    if !has_fvar {
        owned.remove(b"STAT");
    }

    // Replace name records; keep axis/instance nameIDs (>255) on variable fonts.
    let mut new_names = Vec::new();
    if has_fvar && let Some(existing_name) = owned.get(b"name") {
        for rec in parse_name_table(existing_name)? {
            if rec.name_id > 255 {
                new_names.push(rec);
            }
        }
    }
    new_names.extend(identity.name_records.iter().cloned());
    let name_bytes = build_name_table(&new_names)?;
    owned.insert(*b"name", name_bytes);

    // Read source unitsPerEm and compute vertical-metric scale ratio.
    let target_upm = owned
        .get(b"head")
        .ok_or(FontError::MissingTable("head"))
        .and_then(|h| read_u16_be(h, 18))?;
    let donor_upm = identity.units_per_em.max(1);
    let scale = if donor_upm != target_upm {
        f64::from(target_upm) / f64::from(donor_upm)
    } else {
        1.0
    };

    // Update head.macStyle.
    if let Some(head) = owned.get_mut(b"head")
        && head.len() >= 46
    {
        write_u16_be(head, 44, identity.mac_style)?;
    }

    // Update post.italicAngle.
    if let Some(post) = owned.get_mut(b"post")
        && post.len() >= 8
    {
        write_i32_be(post, 4, identity.post_italic_angle_raw)?;
    }

    // Upgrade and update OS/2 table.
    if let Some(os2) = owned.get_mut(b"OS/2") {
        let old_ver = read_u16_be(os2, 0).unwrap_or(0);
        let target_ver = identity.os2_version;
        let needed = os2_min_size(target_ver);
        if os2.len() < needed {
            os2.resize(needed, 0);
        }
        // Populate sensible defaults when upgrading across OS/2 versions.
        if target_ver >= 2 && old_ver < 2 {
            write_i16_be(os2, 86, (f64::from(target_upm) * 0.5).round() as i16)?; // sxHeight
            write_i16_be(os2, 88, (f64::from(target_upm) * 0.7).round() as i16)?; // sCapHeight
            write_u16_be(os2, 90, 0)?; // usDefaultChar
            write_u16_be(os2, 92, 32)?; // usBreakChar (' ')
            write_u16_be(os2, 94, 1)?; // usMaxContext
        }
        if target_ver >= 5 && old_ver < 5 {
            write_u16_be(os2, 96, identity.us_lower_optical_point_size.unwrap_or(0))?;
            write_u16_be(
                os2,
                98,
                identity.us_upper_optical_point_size.unwrap_or(0xFFFF / 20),
            )?;
        }

        write_u16_be(os2, 0, target_ver)?;
        write_u16_be(os2, 4, identity.os2_weight)?;
        write_u16_be(os2, 6, identity.os2_width)?;
        if let Some(panose) = identity.os2_panose
            && os2.len() >= 42
        {
            os2[32..42].copy_from_slice(&panose);
        }
        write_u16_be(os2, 62, identity.os2_fs_selection)?;

        if normalize_metrics {
            if let Some(v) = identity.s_typo_ascender {
                write_i16_be(os2, 68, scale_i16(v, scale))?;
            }
            if let Some(v) = identity.s_typo_descender {
                write_i16_be(os2, 70, scale_i16(v, scale))?;
            }
            if let Some(v) = identity.s_typo_line_gap {
                write_i16_be(os2, 72, scale_i16(v, scale))?;
            }
            if let Some(v) = identity.us_win_ascent {
                write_u16_be(os2, 74, scale_u16(v, scale))?;
            }
            if let Some(v) = identity.us_win_descent {
                write_u16_be(os2, 76, scale_u16(v, scale))?;
            }
        }
    }

    // Normalize hhea vertical line metrics proportionally to match donor proportions.
    if normalize_metrics
        && let Some(hhea) = owned.get_mut(b"hhea")
        && hhea.len() >= 10
    {
        if let Some(v) = identity.hhea_ascent {
            write_i16_be(hhea, 4, scale_i16(v, scale))?;
        }
        if let Some(v) = identity.hhea_descent {
            write_i16_be(hhea, 6, scale_i16(v, scale))?;
        }
        if let Some(v) = identity.hhea_line_gap {
            write_i16_be(hhea, 8, scale_i16(v, scale))?;
        }
    }

    serialize_sfnt(sfnt.sfnt_version, &owned)
}

/// Builds a compiled identity-cloned TrueType font file on disk.
pub fn build_system_font(
    source_path: &Path,
    donor_path: &Path,
    output_path: &Path,
    normalize_metrics: bool,
) -> FontResult<PathBuf> {
    let source_bytes = fs::read(source_path).map_err(|source| FontError::Io {
        path: source_path.display().to_string(),
        source,
    })?;
    let identity = read_font_identity(donor_path)?;
    let built = apply_identity_bytes(&source_bytes, &identity, normalize_metrics)?;
    if let Some(parent) = output_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|source| FontError::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }
    fs::write(output_path, built).map_err(|source| FontError::Io {
        path: output_path.display().to_string(),
        source,
    })?;
    Ok(output_path.to_path_buf())
}

/// Inspects a TrueType Collection (`.ttc`) file header on disk.
pub fn inspect_ttc(path: &Path) -> FontResult<TtcHeader> {
    let bytes = fs::read(path).map_err(|source| FontError::Io {
        path: path.display().to_string(),
        source,
    })?;
    inspect_ttc_bytes(&bytes)
}

/// Inspects a TrueType Collection (`.ttc`) header from raw bytes.
pub fn inspect_ttc_bytes(bytes: &[u8]) -> FontResult<TtcHeader> {
    if bytes.len() < 12 {
        return Err(FontError::Malformed("file smaller than TTC header".into()));
    }
    let tag = &bytes[0..4];
    if tag != b"ttcf" {
        return Err(FontError::UnsupportedFormat(
            "File does not begin with 'ttcf' TrueType Collection signature.".into(),
        ));
    }
    let major_version = read_u16_be(bytes, 4)?;
    let minor_version = read_u16_be(bytes, 6)?;
    let num_fonts = read_u32_be(bytes, 8)?;
    let mut table_directory_offsets = Vec::with_capacity(num_fonts as usize);
    for i in 0..(num_fonts as usize) {
        table_directory_offsets.push(read_u32_be(bytes, 12 + i * 4)?);
    }
    Ok(TtcHeader {
        major_version,
        minor_version,
        num_fonts,
        table_directory_offsets,
    })
}

/// Checks whether a candidate font file matches expected authentic system font traits.
#[must_use]
pub fn is_authentic_font(path: &Path, spec: &AuthenticitySpec) -> bool {
    let Ok(meta) = inspect_font(path) else {
        return false;
    };
    is_authentic_metadata(&meta, spec)
}

/// Checks whether parsed [`FontMetadata`] satisfies an [`AuthenticitySpec`].
#[must_use]
pub fn is_authentic_metadata(meta: &FontMetadata, spec: &AuthenticitySpec) -> bool {
    if let Some(ref expected_family) = spec.family_label
        && !expected_family.trim().is_empty()
        && expected_family.trim().to_lowercase() != meta.family_name.trim().to_lowercase()
    {
        return false;
    }

    if !spec.manufacturers.is_empty() {
        let actual = meta.manufacturer.trim().to_lowercase();
        if actual.is_empty() {
            return false;
        }
        let matches = spec.manufacturers.iter().any(|m| {
            let exp = m.trim().to_lowercase();
            !exp.is_empty() && (exp.contains(&actual) || actual.contains(&exp))
        });
        if !matches {
            return false;
        }
    }

    if let Some(expected_italic) = spec.is_italic
        && expected_italic != meta.is_italic
    {
        return false;
    }

    if let Some(expected_weight) = spec.weight_class
        && (i32::from(meta.weight_class) - i32::from(expected_weight)).abs() > 100
    {
        return false;
    }

    if let Some(expected_glyphs) = spec.glyph_count
        && expected_glyphs > 0
    {
        let diff = (f64::from(meta.num_glyphs) - f64::from(expected_glyphs)).abs();
        if diff > 0.20 * f64::from(expected_glyphs) {
            return false;
        }
    }

    if let Some(min_glyphs) = spec.min_glyph_count
        && meta.num_glyphs < min_glyphs
    {
        return false;
    }

    true
}

#[cfg(test)]
pub(crate) mod test_helpers {
    use super::*;

    /// Synthesizes a minimal spec-valid TrueType `.ttf` buffer for deterministic unit tests.
    pub fn build_synthetic_ttf(
        family: &str,
        subfamily: &str,
        manufacturer: &str,
        weight_class: u16,
        italic: bool,
        units_per_em: u16,
        variable: bool,
    ) -> Vec<u8> {
        let mut tables = BTreeMap::new();

        // head (54 bytes)
        let mut head = vec![0u8; 54];
        write_u32_be(&mut head, 0, 0x0001_0000).expect("head version");
        write_u32_be(&mut head, 12, 0x5F0F_3CF5).expect("magic");
        write_u16_be(&mut head, 18, units_per_em).expect("upm");
        let mac_style = (u16::from(weight_class >= 650)) | (u16::from(italic) << 1);
        write_u16_be(&mut head, 44, mac_style).expect("macStyle");
        tables.insert(*b"head", head);

        // hhea (36 bytes)
        let mut hhea = vec![0u8; 36];
        write_u32_be(&mut hhea, 0, 0x0001_0000).expect("hhea version");
        write_i16_be(&mut hhea, 4, (units_per_em as i16) * 4 / 5).expect("ascent");
        write_i16_be(&mut hhea, 6, -((units_per_em as i16) / 5)).expect("descent");
        write_i16_be(&mut hhea, 8, (units_per_em as i16) / 10).expect("lineGap");
        tables.insert(*b"hhea", hhea);

        // maxp (6 bytes v0.5/1.0 header)
        let mut maxp = vec![0u8; 6];
        write_u32_be(&mut maxp, 0, 0x0001_0000).expect("maxp version");
        write_u16_be(&mut maxp, 4, 256).expect("numGlyphs");
        tables.insert(*b"maxp", maxp);

        // OS/2 v4 (96 bytes)
        let mut os2 = vec![0u8; 96];
        write_u16_be(&mut os2, 0, 4).expect("os2 version");
        write_u16_be(&mut os2, 4, weight_class).expect("weight");
        write_u16_be(&mut os2, 6, 5).expect("width");
        os2[32..42].copy_from_slice(&[2, 11, 5, 2, 4, 2, 4, 2, 2, 3]);
        let mut fs_sel = 0u16;
        if italic {
            fs_sel |= 0x0001;
        }
        if weight_class >= 650 {
            fs_sel |= 0x0020;
        }
        if fs_sel == 0 {
            fs_sel |= 0x0040;
        }
        write_u16_be(&mut os2, 62, fs_sel).expect("fsSelection");
        write_i16_be(&mut os2, 68, (units_per_em as i16) * 4 / 5).expect("sTypoAsc");
        write_i16_be(&mut os2, 70, -((units_per_em as i16) / 5)).expect("sTypoDesc");
        write_i16_be(&mut os2, 72, 0).expect("sTypoGap");
        write_u16_be(&mut os2, 74, units_per_em).expect("winAsc");
        write_u16_be(&mut os2, 76, units_per_em / 4).expect("winDesc");
        tables.insert(*b"OS/2", os2);

        // post (32 bytes)
        let mut post = vec![0u8; 32];
        write_u32_be(&mut post, 0, 0x0003_0000).expect("post format 3");
        write_i32_be(&mut post, 4, if italic { -12 << 16 } else { 0 }).expect("italicAngle");
        tables.insert(*b"post", post);

        // glyf marker
        tables.insert(*b"glyf", vec![0u8; 16]);
        // DSIG marker (should be stripped on clone)
        tables.insert(*b"DSIG", vec![0u8; 8]);
        // STAT marker (stripped for static, kept for variable)
        tables.insert(*b"STAT", vec![0u8; 8]);

        let mut records = vec![
            NameRecord {
                name_id: 1,
                platform_id: 3,
                encoding_id: 1,
                language_id: 0x0409,
                value: family.to_string(),
            },
            NameRecord {
                name_id: 2,
                platform_id: 3,
                encoding_id: 1,
                language_id: 0x0409,
                value: subfamily.to_string(),
            },
            NameRecord {
                name_id: 4,
                platform_id: 3,
                encoding_id: 1,
                language_id: 0x0409,
                value: format!("{family} {subfamily}"),
            },
            NameRecord {
                name_id: 6,
                platform_id: 3,
                encoding_id: 1,
                language_id: 0x0409,
                value: format!("{family}-{subfamily}").replace(' ', ""),
            },
            NameRecord {
                name_id: 8,
                platform_id: 3,
                encoding_id: 1,
                language_id: 0x0409,
                value: manufacturer.to_string(),
            },
        ];
        if variable {
            tables.insert(*b"fvar", vec![0u8; 16]);
            records.push(NameRecord {
                name_id: 256,
                platform_id: 3,
                encoding_id: 1,
                language_id: 0x0409,
                value: "Weight".to_string(),
            });
        }
        let name_table = build_name_table(&records).expect("name table");
        tables.insert(*b"name", name_table);

        serialize_sfnt(0x0001_0000, &tables).expect("serialize sfnt")
    }
}

#[cfg(test)]
mod tests {
    use super::test_helpers::build_synthetic_ttf;
    use super::*;

    #[test]
    fn inspect_and_clone_identity_preserves_validity_and_scales_metrics() {
        let donor =
            build_synthetic_ttf("Segoe UI", "Regular", "Microsoft", 400, false, 2048, false);
        let source = build_synthetic_ttf("Inter", "Regular", "RSMS", 400, false, 1000, false);

        let identity = read_font_identity_bytes(&donor).expect("read donor identity");
        let built = apply_identity_bytes(&source, &identity, true).expect("apply identity");
        let meta = inspect_font_bytes(&built).expect("inspect cloned font");

        assert_eq!(meta.family_name, "Segoe UI");
        assert_eq!(meta.manufacturer, "Microsoft");
        assert_eq!(meta.units_per_em, 1000);
        assert!(!meta.has_dsig);
        assert!(!meta.has_stat);
        // Donor hhea ascent = 2048 * 4 / 5 = 1638; scaled to 1000 UPM = ~800
        assert_eq!(meta.hhea_ascent, Some(800));
        assert_eq!(meta.us_win_ascent, Some(1000));
        // Whole-font checksum must sum to 0xB1B0AFBA.
        assert_eq!(calc_table_checksum(&built), 0xB1B0_AFBA);
    }

    #[test]
    fn variable_font_keeps_stat_and_axis_names() {
        let donor = build_synthetic_ttf(
            "Segoe UI Variable",
            "Regular",
            "Microsoft",
            400,
            false,
            2048,
            false,
        );
        let source = build_synthetic_ttf("GeistVF", "Regular", "Vercel", 400, false, 1000, true);

        let identity = read_font_identity_bytes(&donor).expect("donor");
        let built = apply_identity_bytes(&source, &identity, true).expect("apply");
        let meta = inspect_font_bytes(&built).expect("inspect");
        assert!(meta.is_variable);
        assert!(meta.has_stat);
        assert_eq!(meta.family_name, "Segoe UI Variable");

        let parsed = parse_sfnt_tables(&built).expect("tables");
        let names = parse_name_table(parsed.tables.get(b"name").expect("name")).expect("names");
        assert!(
            names
                .iter()
                .any(|r| r.name_id == 256 && r.value == "Weight")
        );
    }

    #[test]
    fn rejects_cff_otf_and_corrupted_bytes() {
        let otf = b"OTTO\x00\x01\x00\x00\x00\x00\x00\x00";
        assert!(matches!(
            inspect_font_bytes(otf),
            Err(FontError::UnsupportedFormat(_))
        ));
        assert!(matches!(
            inspect_font_bytes(b"short"),
            Err(FontError::Malformed(_))
        ));
    }

    #[test]
    fn authenticity_check_matches_expected_profile() {
        let donor = build_synthetic_ttf(
            "Segoe UI",
            "Bold",
            "Microsoft Corporation",
            700,
            false,
            2048,
            false,
        );
        let meta = inspect_font_bytes(&donor).expect("meta");
        let spec = AuthenticitySpec::from_metadata(&meta);
        assert!(is_authentic_metadata(&meta, &spec));

        let imposter = build_synthetic_ttf("Inter", "Bold", "Someone", 700, false, 1000, false);
        let imp_meta = inspect_font_bytes(&imposter).expect("imp meta");
        assert!(!is_authentic_metadata(&imp_meta, &spec));
    }
}
