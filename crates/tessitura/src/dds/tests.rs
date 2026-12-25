// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

/// A DDS header describing a BC7 surface with a full mip chain, followed by
/// exactly as much data as it claims.
fn bc7(width: u32, height: u32, mips: u32) -> Vec<u8> {
    let mut out = header(width, height, mips, Some(98));
    for mip in 0..mips {
        let (w, h) = ((width >> mip).max(1), (height >> mip).max(1));
        out.extend(std::iter::repeat_n(0u8, Format::Bc7.bytes_for(w, h)));
    }
    out
}

fn header(width: u32, height: u32, mips: u32, dxgi: Option<u32>) -> Vec<u8> {
    let mut out = vec![0u8; if dxgi.is_some() { 148 } else { 128 }];
    out[0..4].copy_from_slice(b"DDS ");
    out[12..16].copy_from_slice(&height.to_le_bytes());
    out[16..20].copy_from_slice(&width.to_le_bytes());
    out[28..32].copy_from_slice(&mips.to_le_bytes());
    match dxgi {
        Some(id) => {
            out[84..88].copy_from_slice(b"DX10");
            out[128..132].copy_from_slice(&id.to_le_bytes());
        }
        None => out[84..88].copy_from_slice(b"DXT1"),
    }
    out
}

#[test]
fn a_header_yields_the_format_and_the_size() {
    let bytes = bc7(256, 128, 9);
    let dds = Dds::read(&bytes).unwrap();

    assert_eq!(dds.format(), Format::Bc7);
    assert_eq!((dds.width(), dds.height()), (256, 128));
    assert_eq!(dds.mips(), 9);
}

#[test]
fn a_file_that_is_not_a_dds_is_refused() {
    assert_eq!(Dds::read(b"not a texture").unwrap_err(), Refusal::NotDds);
    assert_eq!(Dds::read(&[]).unwrap_err(), Refusal::NotDds);
    // The magic is right and there is no header behind it.
    assert_eq!(Dds::read(b"DDS ").unwrap_err(), Refusal::NotDds);
}

#[test]
fn a_format_this_does_not_read_is_named_in_the_refusal() {
    let refused = Dds::read(&header(64, 64, 1, Some(24))).unwrap_err();
    assert_eq!(refused, Refusal::Format(crate::Stated::Dxgi(24)));
    assert_eq!(refused.to_string(), "DXGI_FORMAT_R10G10B10A2_UNORM is not a texture format this reads");
    let mut legacy = header(64, 64, 1, None);
    legacy[84..88].copy_from_slice(&[37, 0, 0, 0]);
    assert_eq!(Dds::read(&legacy).unwrap_err().to_string(), "FourCC 37 is not a texture format this reads");
    legacy[84..88].copy_from_slice(b"XXXX");
    assert_eq!(Dds::read(&legacy).unwrap_err().to_string(), "FourCC XXXX is not a texture format this reads");
}

#[test]
fn a_surface_with_no_size_is_refused() {
    assert_eq!(
        Dds::read(&header(0, 64, 1, Some(98))).unwrap_err(),
        Refusal::Empty
    );
}

/// The mip-count flag is routinely wrong in real files, so the
/// count is clamped by what the dimensions can support rather than trusted.
#[test]
fn a_mip_count_larger_than_the_surface_allows_is_clamped() {
    let bytes = header(16, 16, 99, Some(98));
    assert_eq!(Dds::read(&bytes).unwrap().mips(), 5); // 16, 8, 4, 2, 1
}

#[test]
fn a_file_claiming_no_mips_still_has_its_top_surface() {
    let bytes = header(16, 16, 0, Some(98));
    assert_eq!(Dds::read(&bytes).unwrap().mips(), 1);
}

#[test]
fn each_mip_halves_and_never_reaches_zero() {
    let bytes = bc7(8, 4, 4);
    let dds = Dds::read(&bytes).unwrap();

    assert_eq!(dds.size_of(0), (8, 4));
    assert_eq!(dds.size_of(1), (4, 2));
    assert_eq!(dds.size_of(2), (2, 1));
    assert_eq!(dds.size_of(3), (1, 1));
}

/// A small picture wants a handful of blocks, not 16 megapixels. The mip chain
/// already holds the small version.
#[test]
fn the_smallest_useful_mip_is_found_rather_than_the_whole_surface() {
    let bytes = bc7(4096, 4096, 13);
    let dds = Dds::read(&bytes).unwrap();

    let mip = dds.smallest_at_least(32);
    assert_eq!(dds.size_of(mip), (32, 32));
    // Which is 64 blocks against the top surface's million.
    assert_eq!(dds.level(mip).unwrap().len(), 8 * 8 * 16);
}

#[test]
fn asking_for_a_size_the_chain_does_not_reach_gives_the_largest_there_is() {
    let bytes = bc7(16, 16, 5);
    let dds = Dds::read(&bytes).unwrap();

    assert_eq!(dds.smallest_at_least(64), 0);
    assert_eq!(dds.size_of(dds.smallest_at_least(64)), (16, 16));
}

#[test]
fn the_largest_mip_within_a_side_is_the_first_no_side_of_which_passes_it() {
    let tall = Header::read(&bc7(1024, 512, 11)).unwrap();
    assert_eq!(tall.largest_within(256), 2);
    assert_eq!(tall.largest_within(255), 3);
    assert_eq!(Header::read(&bc7(1024, 512, 2)).unwrap().largest_within(256), 2);
}

#[test]
fn a_chain_is_read_after_its_files_top_only_where_it_holds_each_level_below_it() {
    let own = Header::read(&bc7(16, 16, 1)).unwrap();
    let chain = Header::read(&bc7(8, 8, 4)).unwrap();
    let levels = own.chained(148 + 256, &chain, 148 + 64 + 16 + 16 + 16).unwrap();
    assert_eq!(levels.offsets, [148, 148, 148 + 64, 148 + 80, 148 + 96]);
    assert_eq!(levels.pitches, [64, 32, 16, 16, 16]);
    assert!(own.chained(148 + 256, &Header::read(&bc7(8, 8, 3)).unwrap(), 4096).is_none());
    assert!(own.chained(148 + 256, &Header::read(&bc7(4, 4, 3)).unwrap(), 4096).is_none());
    assert!(own.chained(148 + 255, &chain, 4096).is_none());
}

#[test]
fn a_small_file_is_read_after_a_textures_own_levels_only_where_it_holds_each_level_from_its_first_down() {
    let own = Header::read(&bc7(16, 16, 1)).unwrap();
    let small = Header::read(&bc7(4, 4, 3)).unwrap();
    let levels = own.over_small(148 + 256, &small, 148 + 48, 2).unwrap();
    assert_eq!(levels.offsets, [148, 0, 148, 148 + 16, 148 + 32]);
    assert_eq!(levels.pitches, [64, 0, 16, 16, 16]);
    assert!(own.over_small(148 + 256, &small, 148 + 48, 1).is_none());
    assert!(own.over_small(148 + 256, &Header::read(&bc7(4, 4, 2)).unwrap(), 148 + 48, 2).is_none());
    assert!(Header::read(&bc7(16, 16, 3)).unwrap().over_small(4096, &small, 148 + 48, 2).is_none());
    assert!(own.over_small(148 + 256, &small, 148 + 47, 2).is_none());
}

fn cube(width: u32, height: u32, mips: u32) -> Vec<u8> {
    let mut out = bc7(width, height, mips);
    out[136..140].copy_from_slice(&4u32.to_le_bytes());
    let face = out.len() - 148;
    out.extend(std::iter::repeat_n(0u8, 5 * face));
    out
}

#[test]
fn a_header_flagging_six_square_faces_of_the_levels_it_claims_is_a_cube_map() {
    assert_eq!(Header::read(&cube(8, 8, 3)).unwrap().faces, Faces::Cube);
    let mut array = cube(8, 8, 3);
    array[140..144].copy_from_slice(&6u32.to_le_bytes());
    assert_eq!(Header::read(&array).unwrap().faces, Faces::One);
    assert_eq!(Header::read(&cube(16, 8, 3)).unwrap().faces, Faces::One);
    let mut overclaimed = cube(8, 8, 3);
    overclaimed[28..32].copy_from_slice(&9u32.to_le_bytes());
    assert_eq!(Header::read(&overclaimed).unwrap().faces, Faces::One);
    let mut legacy = header(8, 8, 1, None);
    legacy[112..116].copy_from_slice(&0xfe00u32.to_le_bytes());
    assert_eq!(Header::read(&legacy).unwrap().faces, Faces::Cube);
    legacy[112..116].copy_from_slice(&0x0600u32.to_le_bytes());
    assert_eq!(Header::read(&legacy).unwrap().faces, Faces::One);
}

#[test]
fn a_cube_maps_levels_are_listed_face_by_face_and_never_chained() {
    let bytes = cube(8, 8, 3);
    let header = Header::read(&bytes).unwrap();
    let levels = header.levels(bytes.len()).unwrap();
    assert_eq!(levels.offsets.len(), 18);
    assert_eq!(&levels.offsets[3..6], &[148 + 96, 148 + 96 + 64, 148 + 96 + 80]);
    assert!(header.levels(bytes.len() - 1).is_none());
    let dds = Dds::read(&bytes).unwrap();
    assert_eq!(dds.face_level(1, 0).unwrap().as_ptr(), bytes[148 + 96..].as_ptr());
    assert!(dds.face_level(5, 2).is_ok() && Dds::read(&bytes[..bytes.len() - 1]).unwrap().face_level(5, 2).is_err());
    assert!(header.chained(bytes.len(), &Header::read(&bc7(4, 4, 3)).unwrap(), 4096).is_none());
}

#[test]
fn every_mip_of_a_whole_file_is_reachable() {
    let bytes = bc7(64, 64, 7);
    let dds = Dds::read(&bytes).unwrap();

    for mip in 0..dds.mips() {
        let (w, h) = dds.size_of(mip);
        assert_eq!(
            dds.level(mip).unwrap().len(),
            Format::Bc7.bytes_for(w, h),
            "mip {mip}"
        );
    }
    assert!(dds.level(dds.mips()).is_err());
}

/// An interrupted download leaves one of these, and walking a mip chain off the
/// end of a slice is a panic rather than a message.
#[test]
fn a_truncated_file_is_refused_rather_than_read_past() {
    let whole = bc7(256, 256, 9);
    let cut = &whole[..whole.len() - 64];
    let dds = Dds::read(cut).unwrap();

    // The header still parses; the last mips are simply not there.
    assert!(matches!(
        dds.level(dds.mips() - 1),
        Err(Refusal::Truncated { .. })
    ));
    assert!(dds.level(0).is_ok(), "the top surface is still whole");
}

#[test]
fn a_pre_dx10_header_is_read_too() {
    let mut bytes = header(8, 8, 1, None);
    bytes.extend(std::iter::repeat_n(0u8, Format::Bc1.bytes_for(8, 8)));
    let dds = Dds::read(&bytes).unwrap();

    assert_eq!(dds.format(), Format::Bc1);
    assert_eq!(dds.level(0).unwrap().len(), 32);
}

#[test]
fn a_sample_reads_a_fraction_of_a_chainless_surface() {
    let bytes = bc7(4096, 4096, 1);
    let dds = Dds::read(&bytes).unwrap();
    let sample = dds.header.sample(0, 24).unwrap();

    assert_eq!(sample.ranges.len(), 24);
    assert_eq!((sample.width, sample.height), (4096, 96));
    // 24 rows of 1024 blocks against a surface of a million.
    assert_eq!(sample.len(), 24 * 1024 * 16);
    assert!(sample.len() * 40 < Format::Bc7.bytes_for(4096, 4096));
}

/// Taken from the top, a sample would see a picture's empty margin.
#[test]
fn a_sample_is_spread_across_the_surface_rather_than_taken_from_one_end() {
    let bytes = bc7(64, 64, 1);
    let dds = Dds::read(&bytes).unwrap();
    let sample = dds.header.sample(0, 4).unwrap();

    let row = Format::Bc7.bytes_for(64, 4);
    let starts: Vec<usize> = sample.ranges.iter().map(|r| r.start - 148).collect();
    assert_eq!(starts, [0, 4 * row, 8 * row, 12 * row]);
}

/// The pieces are whole rows of storage, so stacking them is a surface in its
/// own right — which is the property that makes this valid at all.
#[test]
fn a_sample_stacks_into_a_surface_of_its_own() {
    let bytes = bc7(32, 64, 1);
    let dds = Dds::read(&bytes).unwrap();
    let sample = dds.header.sample(0, 8).unwrap();

    assert_eq!(
        sample.len(),
        Format::Bc7.bytes_for(sample.width, sample.height)
    );
}

#[test]
fn asking_for_more_rows_than_there_are_gives_what_there_is() {
    let bytes = bc7(8, 8, 1);
    let dds = Dds::read(&bytes).unwrap();
    let sample = dds.header.sample(0, 100).unwrap();

    // 8 pixels tall is two rows of blocks.
    assert_eq!(sample.ranges.len(), 2);
    assert_eq!(sample.height, 8);
    assert!(!sample.is_empty());
}

#[test]
fn a_sample_of_an_uncompressed_surface_walks_pixel_rows() {
    let mut bytes = header(4, 8, 1, Some(87));
    bytes.extend(std::iter::repeat_n(0u8, 4 * 8 * 4));
    let dds = Dds::read(&bytes).unwrap();
    let sample = dds.header.sample(0, 4).unwrap();

    assert_eq!(sample.ranges.len(), 4);
    assert_eq!((sample.width, sample.height), (4, 4));
    assert_eq!(sample.ranges[0].len(), 16, "one row of four pixels");
}

/// A chained texture already has a small version, and sampling it should not
/// reach outside the mip it was asked for.
#[test]
fn a_sample_of_a_small_mip_stays_inside_it() {
    let bytes = bc7(256, 256, 9);
    let dds = Dds::read(&bytes).unwrap();
    let mip = dds.smallest_at_least(32);
    let whole = dds.header.range_of(mip).unwrap();
    let sample = dds.header.sample(mip, 24).unwrap();

    for range in &sample.ranges {
        assert!(
            range.start >= whole.start && range.end <= whole.end,
            "{range:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// Decoding
// ---------------------------------------------------------------------------

/// One BC1 block of a single colour, decoded. Proves the pipeline end to end —
/// header, mip offset, decode, and the channel order coming out right.
#[test]
fn a_block_decodes_to_the_colour_it_encodes() {
    let mut bytes = header(4, 4, 1, None);
    // BC1: two RGB565 endpoints then two bits a pixel. Both endpoints pure red,
    // every index 0.
    let red = 0xF800u16;
    bytes.extend(red.to_le_bytes());
    bytes.extend(red.to_le_bytes());
    bytes.extend([0, 0, 0, 0]);

    let dds = Dds::read(&bytes).unwrap();
    let image = crate::decode(&dds, 0).unwrap();

    assert_eq!((image.width, image.height), (4, 4));
    assert_eq!(image.rgba.len(), 4 * 4 * 4);
    for [r, g, b, a] in image.pixels() {
        assert!(r > 240 && g < 16 && b < 16, "got {r},{g},{b}");
        assert_eq!(a, 255);
    }
}

#[test]
fn an_uncompressed_surface_keeps_its_channel_order() {
    let mut bytes = header(2, 1, 1, Some(87)); // BGRA8
    bytes.extend([10, 20, 30, 255]); // B, G, R, A
    bytes.extend([40, 50, 60, 128]);

    let image = crate::decode(&Dds::read(&bytes).unwrap(), 0).unwrap();
    let pixels: Vec<[u8; 4]> = image.pixels().collect();

    assert_eq!(pixels[0], [30, 20, 10, 255]);
    assert_eq!(pixels[1], [60, 50, 40, 128]);
}

/// A sample of every row is one read, not one per row.
#[test]
fn touching_ranges_are_one_run() {
    let bytes = bc7(64, 64, 1);
    let header = Header::read(&bytes).unwrap();

    let sample = header.sample(0, 16).unwrap();
    assert_eq!((sample.width, sample.height), (64, 64));
    assert_eq!(sample.ranges.len(), 16);
    assert_eq!(sample.runs().len(), 1);
    assert_eq!(sample.runs()[0].len(), sample.len());
}

#[test]
fn a_written_dds_reads_back_as_the_surfaces_it_was_given() {
    let mip0 = vec![7u8; 8 * 8 / 16 * 16];
    let mip1 = vec![9u8; 16];
    let file = super::write(98, 8, 8, &[&mip0, &mip1]).unwrap();
    let dds = crate::Dds::read(&file).unwrap();
    assert_eq!(dds.header.width, 8);
    assert_eq!(dds.header.height, 8);
    assert_eq!(dds.header.mips, 2);
    assert_eq!(dds.header.format, crate::Format::Bc7);
    assert_eq!(&file[dds.header.range_of(0).unwrap()], &mip0[..]);
    assert_eq!(&file[dds.header.range_of(1).unwrap()], &mip1[..]);
}

#[test]
fn a_surface_whose_bytes_do_not_match_its_size_is_refused() {
    assert!(super::write(98, 8, 8, &[&[0u8; 8]]).is_err());
    assert!(super::write(4242, 8, 8, &[&[0u8; 64]]).is_err());
    assert!(super::write(98, 0, 8, &[&[0u8; 64]]).is_err());
}

#[test]
fn the_dxgi_number_a_file_states_is_the_one_it_reads_back() {
    for dxgi in [71u32, 72, 77, 78, 80, 83, 98, 99, 28, 61, 87] {
        let format = crate::Format::from_dxgi(dxgi).unwrap();
        let mip0 = vec![3u8; format.bytes_for(8, 8)];
        let file = super::write(dxgi, 8, 8, &[&mip0]).unwrap();
        let dds = crate::Dds::read(&file).unwrap();
        assert_eq!(dds.dxgi(), dxgi, "{dxgi}");
        assert_eq!(dds.header.dxgi, dxgi, "{dxgi}");
        assert_eq!(format.dxgi(crate::Format::is_srgb(dxgi)), dxgi, "{dxgi}");
    }
}

#[test]
fn a_pre_dx10_file_reports_the_number_its_class_is_written_as() {
    let mut file = super::write(71, 8, 8, &[&[0u8; 32]]).unwrap();
    file[84..88].copy_from_slice(b"DXT1");
    let dds = crate::Dds::read(&file).unwrap();
    assert_eq!(dds.format(), crate::Format::Bc1);
    assert_eq!(dds.dxgi(), 71);
    for (fourcc, dxgi) in [(b"BC4S", 81), (b"BC5S", 84), (b"BC4U", 80), (b"BC5U", 83)] {
        file[84..88].copy_from_slice(fourcc);
        assert_eq!(Header::read(&file).unwrap().dxgi, dxgi);
    }
}

#[test]
fn a_pre_dx10_uncompressed_file_reads_in_the_channel_order_its_masks_give() {
    let read = |red: u32, blue: u32| {
        let mut file = super::write(28, 8, 8, &[&[0u8; 256]]).unwrap();
        file[84..88].copy_from_slice(&[0; 4]);
        file[88..92].copy_from_slice(&32u32.to_le_bytes());
        file[92..96].copy_from_slice(&red.to_le_bytes());
        file[100..104].copy_from_slice(&blue.to_le_bytes());
        let dds = crate::Dds::read(&file).unwrap();
        (dds.format(), dds.dxgi())
    };
    assert_eq!(read(0xff, 0xff_0000), (crate::Format::Rgba8, 28));
    assert_eq!(read(0xff_0000, 0xff), (crate::Format::Bgra8, 87));
}

#[test]
fn a_header_claiming_a_side_past_any_texture_is_refused_before_a_size_is_counted_from_it() {
    let read = |width, height| Header::read(&header(width, height, 40, Some(10))).map(|header| (header.width, header.height));
    assert_eq!((read(1 << 20, 1), read(1, 1 << 20)), (Ok((1 << 20, 1)), Ok((1, 1 << 20))));
    assert_eq!((read(u32::MAX, 4), read(4, (1 << 20) + 1)), (Err(Refusal::Side(u32::MAX)), Err(Refusal::Side((1 << 20) + 1))));
    let mut deepest = header(1 << 20, 1 << 20, 21, Some(10));
    deepest[24..28].copy_from_slice(&(1u32 << 20).to_le_bytes());
    deepest[132..136].copy_from_slice(&4u32.to_le_bytes());
    let whole = Header::read(&deepest).unwrap();
    assert!((whole.depth, whole.mips) == (1 << 20, 21) && whole.range_of(20).unwrap().end > 1 << 62);
    deepest[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(Header::read(&deepest).unwrap_err(), Refusal::Side(u32::MAX));
    deepest[132..136].copy_from_slice(&3u32.to_le_bytes());
    deepest[140..144].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(Header::read(&deepest).unwrap().face_range_of(u32::MAX - 1, 20).unwrap(), usize::MAX..usize::MAX);
}

#[test]
fn a_volumes_levels_are_the_first_slice_of_each_past_every_slice_of_those_above() {
    let slices = |levels: &[(u8, usize)]| levels.iter().flat_map(|&(value, bytes)| std::iter::repeat_n(value, bytes)).collect::<Vec<u8>>();
    let stored = slices(&[(1, 64), (2, 64 * 3), (3, 16), (4, 16), (5, 4)]);
    let mut stated = header(8, 8, 3, Some(61));
    stated[24..28].copy_from_slice(&4u32.to_le_bytes());
    stated[132..136].copy_from_slice(&4u32.to_le_bytes());
    let mut older = header(8, 8, 3, None);
    older[24..28].copy_from_slice(&4u32.to_le_bytes());
    older[84..88].fill(0);
    older[88..92].copy_from_slice(&8u32.to_le_bytes());
    older[112..116].copy_from_slice(&0x20_0000u32.to_le_bytes());
    for file in [stated, older].map(|head| [head, stored.clone()].concat()) {
        let dds = Dds::read(&file).unwrap();
        assert_eq!((dds.header.depth, dds.header.surfaces()), (4, 1));
        assert_eq!([0, 1, 2].map(|mip| dds.level(mip).unwrap().to_vec()), [vec![1; 64], vec![3; 16], vec![5; 4]]);
    }
}

#[test]
fn an_arrays_layers_are_read_one_by_one_and_none_past_the_last() {
    let mut file = header(8, 8, 2, Some(61));
    file[140..144].copy_from_slice(&3u32.to_le_bytes());
    (0..3u8).for_each(|layer| file.extend([layer; 64 + 16]));
    let dds = Dds::read(&file).unwrap();
    assert_eq!((dds.header.layers, dds.header.depth, dds.header.surfaces()), (3, 1, 3));
    assert_eq!(dds.face_level(2, 1), Ok(&[2u8; 16][..]));
    assert_eq!(dds.face_level(3, 0), Err(Refusal::NoSuchSurface { surface: 3, surfaces: 3 }));
    file[136..140].copy_from_slice(&4u32.to_le_bytes());
    let cubes = Header::read(&file).unwrap();
    assert_eq!((cubes.faces, cubes.layers), (Faces::One, 18));
    file[28..32].copy_from_slice(&9u32.to_le_bytes());
    assert_eq!(Header::read(&file).unwrap().layers, 1);
}

#[test]
fn an_older_header_of_two_channels_is_read_and_one_of_signed_pixels_only_at_sixteen_bits_a_channel() {
    let mut bytes = header(4, 2, 1, None);
    bytes[84..88].fill(0);
    bytes[88..92].copy_from_slice(&16u32.to_le_bytes());
    bytes[92..96].copy_from_slice(&0xffu32.to_le_bytes());
    bytes.extend((0..16).collect::<Vec<u8>>());
    let flagged = |flags: u32| [&bytes[..80], &flags.to_le_bytes(), &bytes[84..]].concat();
    let read = flagged(0x2_0001);
    let dds = Dds::read(&read).unwrap();
    assert_eq!((dds.format(), dds.header.dxgi, dds.header.is_srgb()), (Format::Rg8, 49, false));
    assert_eq!(Dds::read(&flagged(0x8_0000)).unwrap_err(), Refusal::Format(crate::Stated::FourCc([0; 4])));
    bytes[88..92].copy_from_slice(&32u32.to_le_bytes());
    bytes[92..96].copy_from_slice(&0xffffu32.to_le_bytes());
    let read = |flags: u32| Header::read(&[&bytes[..80], &flags.to_le_bytes(), &bytes[84..]].concat()).map(|header| (header.format, header.dxgi));
    assert_eq!([0x40, 0x8_0000].map(read), [Ok((Format::Rg16, 35)), Ok((Format::Rg16Snorm, 37))]);
}

#[test]
fn a_written_file_s_header_is_known_without_its_levels() {
    let file = write(99, 8, 4, &[&[0; 32], &[0; 16]]).unwrap();
    assert_eq!(Header::written(99, 8, 4, 2), Header::read(&file));
    assert_eq!([Header::written(99, 0, 4, 1), Header::written(1, 8, 4, 1), Header::written(28, u32::MAX, u32::MAX, 1)], [Err(Refusal::Empty), Err(Refusal::Format(crate::Stated::Dxgi(1))), Err(Refusal::Side(u32::MAX))]);
}
