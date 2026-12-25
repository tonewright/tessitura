// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// Every `DXGI_FORMAT` by its value, 0 to 115, without its `DXGI_FORMAT_` prefix.
pub const NAMES: [&str; 116] = [
    "UNKNOWN", "R32G32B32A32_TYPELESS", "R32G32B32A32_FLOAT", "R32G32B32A32_UINT", "R32G32B32A32_SINT",
    "R32G32B32_TYPELESS", "R32G32B32_FLOAT", "R32G32B32_UINT", "R32G32B32_SINT", "R16G16B16A16_TYPELESS",
    "R16G16B16A16_FLOAT", "R16G16B16A16_UNORM", "R16G16B16A16_UINT", "R16G16B16A16_SNORM", "R16G16B16A16_SINT",
    "R32G32_TYPELESS", "R32G32_FLOAT", "R32G32_UINT", "R32G32_SINT", "R32G8X24_TYPELESS", "D32_FLOAT_S8X24_UINT",
    "R32_FLOAT_X8X24_TYPELESS", "X32_TYPELESS_G8X24_UINT", "R10G10B10A2_TYPELESS", "R10G10B10A2_UNORM",
    "R10G10B10A2_UINT", "R11G11B10_FLOAT", "R8G8B8A8_TYPELESS", "R8G8B8A8_UNORM", "R8G8B8A8_UNORM_SRGB",
    "R8G8B8A8_UINT", "R8G8B8A8_SNORM", "R8G8B8A8_SINT", "R16G16_TYPELESS", "R16G16_FLOAT", "R16G16_UNORM",
    "R16G16_UINT", "R16G16_SNORM", "R16G16_SINT", "R32_TYPELESS", "D32_FLOAT", "R32_FLOAT", "R32_UINT", "R32_SINT",
    "R24G8_TYPELESS", "D24_UNORM_S8_UINT", "R24_UNORM_X8_TYPELESS", "X24_TYPELESS_G8_UINT", "R8G8_TYPELESS",
    "R8G8_UNORM", "R8G8_UINT", "R8G8_SNORM", "R8G8_SINT", "R16_TYPELESS", "R16_FLOAT", "D16_UNORM", "R16_UNORM",
    "R16_UINT", "R16_SNORM", "R16_SINT", "R8_TYPELESS", "R8_UNORM", "R8_UINT", "R8_SNORM", "R8_SINT", "A8_UNORM",
    "R1_UNORM", "R9G9B9E5_SHAREDEXP", "R8G8_B8G8_UNORM", "G8R8_G8B8_UNORM", "BC1_TYPELESS", "BC1_UNORM",
    "BC1_UNORM_SRGB", "BC2_TYPELESS", "BC2_UNORM", "BC2_UNORM_SRGB", "BC3_TYPELESS", "BC3_UNORM", "BC3_UNORM_SRGB",
    "BC4_TYPELESS", "BC4_UNORM", "BC4_SNORM", "BC5_TYPELESS", "BC5_UNORM", "BC5_SNORM", "B5G6R5_UNORM",
    "B5G5R5A1_UNORM", "B8G8R8A8_UNORM", "B8G8R8X8_UNORM", "R10G10B10_XR_BIAS_A2_UNORM", "B8G8R8A8_TYPELESS",
    "B8G8R8A8_UNORM_SRGB", "B8G8R8X8_TYPELESS", "B8G8R8X8_UNORM_SRGB", "BC6H_TYPELESS", "BC6H_UF16", "BC6H_SF16",
    "BC7_TYPELESS", "BC7_UNORM", "BC7_UNORM_SRGB", "AYUV", "Y410", "Y416", "NV12", "P010", "P016", "420_OPAQUE",
    "YUY2", "Y210", "Y216", "NV11", "AI44", "IA44", "P8", "A8P8", "B4G4R4A4_UNORM",
];

const SPELLED: [u32; 36] = [
    2, 3, 6, 7, 10, 11, 12, 13, 14, 16, 17, 20, 24, 25, 26, 28, 29, 30, 31, 32, 34, 35, 36, 37, 40, 41, 42, 45, 49, 54, 55, 57,
    61, 62, 87, 91,
];

pub(crate) fn named(format: u32) -> Option<&'static str> {
    SPELLED.contains(&format).then(|| NAMES[format as usize])
}

/// `DXGI_FORMAT_<name>` for a format an input layout, an index buffer, a pipeline's targets or a typed buffer declares,
/// `DXGI_FORMAT_<number>` for any other.
pub fn format_name(format: u32) -> String {
    match named(format) {
        Some(name) => format!("DXGI_FORMAT_{name}"),
        None => format!("DXGI_FORMAT_{format}"),
    }
}

/// The number a name from [`format_name`] stands for.
pub fn format_number(name: &str) -> Option<u32> {
    let name = name.trim().to_ascii_uppercase();
    let bare = name.strip_prefix("DXGI_FORMAT_")?;
    SPELLED.into_iter().find(|format| NAMES[*format as usize] == bare).or_else(|| bare.parse().ok())
}

/// The format named `name`, without its `DXGI_FORMAT_` prefix, in any case.
pub fn dxgi_named(name: &str) -> Option<u32> {
    NAMES.iter().position(|named| named.eq_ignore_ascii_case(name)).map(|at| at as u32)
}

/// The format a table names: its name without its `DXGI_FORMAT_` prefix, in capitals.
pub fn format_tabled(name: &str) -> Option<u32> {
    NAMES.iter().position(|named| *named == name).map(|at| at as u32)
}
