use pikutracker_core::picotron_cart::{
    MUSIC_IMAGE_BYTES, MusicImage, PicotronCart, PicotronPattern, PicotronRow, PicotronTrack, Pod,
    PxuVariant, Section, Userdata, base64, lz4,
};

const PICOTUNES: &[u8] = include_bytes!("fixtures/picotron/picotunes_v1.p64");

#[test]
fn a_cart_saved_by_picotron_lists_its_sections_in_file_order() {
    let cart = PicotronCart::read(PICOTUNES).unwrap();

    let paths: Vec<&str> = cart
        .sections()
        .iter()
        .map(|section| section.path())
        .collect();
    assert_eq!(
        paths,
        [
            "gfx/",
            "map/",
            "sfx/",
            "main.lua",
            ".info.pod",
            "gfx/.info.pod",
            "gfx/0.gfx",
            "map/.info.pod",
            "map/0.map",
            "sfx/.info.pod",
            "sfx/0.sfx",
            "sfx/10_travel.sfx",
            "sfx/11_puzzle.sfx",
            "sfx/1_demented_mario.sfx",
            "sfx/2_pastoral.sfx",
            "sfx/3_sand.sfx",
            "sfx/4_space.sfx",
            "sfx/5_ice.sfx",
            "sfx/6_nostalgia.sfx",
            "sfx/7_dungeon.sfx",
            "sfx/8_boss.sfx",
            "sfx/9_evil.sfx",
            "sfx/p8instruments.sfx",
        ]
    );
}

#[test]
fn a_cart_saved_by_picotron_writes_back_byte_for_byte() {
    let cart = PicotronCart::read(PICOTUNES).unwrap();

    assert_eq!(cart.write(), PICOTUNES);
}

#[test]
fn base64_uses_underscore_for_62_and_minus_for_63() {
    assert_eq!(base64::encode(&[0xFB, 0xFF]), "_-8=");
    assert_eq!(base64::decode("_-8=").unwrap(), [0xFB, 0xFF]);
}

#[test]
fn base64_round_trips_every_length_of_a_block() {
    let bytes: Vec<u8> = (0..=255).collect();
    for length in 0..8 {
        let encoded = base64::encode(&bytes[..length]);
        assert_eq!(base64::decode(&encoded).unwrap(), &bytes[..length]);
    }
}

#[test]
fn every_binary_section_saved_by_picotron_re_encodes_byte_for_byte() {
    let cart = PicotronCart::read(PICOTUNES).unwrap();

    let binary: Vec<&Section> = cart.sections().iter().filter(|s| s.is_binary()).collect();
    assert_eq!(binary.len(), 15);
    for section in binary {
        let file = section.file().unwrap();
        assert_eq!(
            &Section::binary(section.path(), &file),
            section,
            "{}",
            section.path()
        );
    }
}

fn binary_files() -> Vec<(String, Vec<u8>)> {
    let cart = PicotronCart::read(PICOTUNES).unwrap();
    cart.sections()
        .iter()
        .filter(|section| section.is_binary())
        .map(|section| (section.path().to_owned(), section.file().unwrap()))
        .collect()
}

#[test]
fn a_music_file_saved_by_picotron_is_a_pod_with_its_metadata_and_content() {
    let cart = PicotronCart::read(PICOTUNES).unwrap();
    let file = cart
        .section("sfx/1_demented_mario.sfx")
        .unwrap()
        .file()
        .unwrap();

    let pod = Pod::read(&file).unwrap();

    assert_eq!(
        pod.metadata(),
        "pod,created=\"2025-12-06 12:45:37\",modified=\"2025-12-06 18:01:32\",revision=18"
    );
    assert_eq!(pod.content().len(), 3629);
    assert!(pod.content().starts_with(b"pxu\0"));
}

#[test]
fn every_pod_saved_by_picotron_re_encodes_byte_for_byte() {
    for (path, file) in binary_files() {
        let pod = Pod::read(&file).unwrap();
        assert_eq!(pod.write(), file, "{path}");
    }
}

#[test]
fn a_pod_round_trips_its_metadata_and_content() {
    let content: Vec<u8> = (0..5000u32).map(|n| (n * n % 251) as u8).collect();
    let pod = Pod::new("pod,revision=1", content.clone());

    let read = Pod::read(&pod.write()).unwrap();

    assert_eq!(read.metadata(), "pod,revision=1");
    assert_eq!(read.content(), content);
}

#[test]
fn lz4_round_trips_short_repetitive_and_varied_blocks() {
    let varied: Vec<u8> = (0..200_000u32)
        .map(|n| (n.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    let repetitive: Vec<u8> = (0..100_000u32).map(|n| (n / 7 % 5) as u8).collect();
    for block in [&b""[..], b"a", b"abcdabcdabcdabcd", &repetitive, &varied] {
        let compressed = lz4::compress(block);
        assert_eq!(lz4::decompress(&compressed, block.len()).unwrap(), block);
    }
}

fn music_files() -> Vec<(String, Pod)> {
    binary_files()
        .into_iter()
        .filter(|(path, _)| path.starts_with("sfx/"))
        .map(|(path, file)| (path, Pod::read(&file).unwrap()))
        .collect()
}

#[test]
fn every_music_file_saved_by_picotron_is_one_256_kib_mtf_userdata() {
    let files = music_files();
    assert_eq!(files.len(), 13);
    for (path, pod) in files {
        let userdata = Userdata::read(pod.content()).unwrap();
        assert_eq!(userdata.variant(), PxuVariant::Mtf, "{path}");
        assert_eq!(userdata.dimensions(), [262_144], "{path}");
        assert_eq!(userdata.data().len(), 262_144, "{path}");
    }
}

#[test]
fn every_userdata_saved_by_picotron_re_encodes_byte_for_byte() {
    for (path, pod) in music_files() {
        let userdata = Userdata::read(pod.content()).unwrap();
        assert_eq!(userdata.write(PxuVariant::Mtf), pod.content(), "{path}");
    }
}

#[test]
fn a_raw_userdata_holds_its_bytes_after_the_header() {
    let raw = b"pxu\0\x03\x10\x04\x01\x02\x03\x04";

    let userdata = Userdata::read(raw).unwrap();

    assert_eq!(userdata.variant(), PxuVariant::Raw);
    assert_eq!(userdata.dimensions(), [4]);
    assert_eq!(userdata.data(), [1, 2, 3, 4]);
    assert_eq!(userdata.write(PxuVariant::Raw), raw);
}

#[test]
fn a_userdata_round_trips_through_both_variants() {
    let mut data = vec![0xFF; 300];
    data.extend((0..1000u32).map(|n| (n * 7 % 23) as u8));
    data.extend(vec![9; 70_000]);
    let userdata = Userdata::bytes(data.clone());

    for variant in [PxuVariant::Raw, PxuVariant::Mtf] {
        let read = Userdata::read(&userdata.write(variant)).unwrap();
        assert_eq!(read.variant(), variant);
        assert_eq!(read.dimensions(), [data.len() as u32]);
        assert_eq!(read.data(), data);
    }
}

fn demented_mario() -> MusicImage {
    let cart = PicotronCart::read(PICOTUNES).unwrap();
    let file = cart
        .section("sfx/1_demented_mario.sfx")
        .unwrap()
        .file()
        .unwrap();
    MusicImage::from_music_file(&file).unwrap()
}

#[test]
fn every_music_file_saved_by_picotron_decodes_to_a_music_image() {
    for (path, file) in binary_files() {
        if path.starts_with("sfx/") {
            let image = MusicImage::from_music_file(&file).unwrap();
            assert_eq!(image.bytes().len(), 262_144, "{path}");
        }
    }
    assert_eq!(MUSIC_IMAGE_BYTES, 262_144);
}

#[test]
fn demented_mario_plays_two_channels_through_three_patterns_with_a_loop() {
    let image = demented_mario();

    assert_eq!(
        [image.pattern(0), image.pattern(1), image.pattern(2)],
        [
            PicotronPattern::new([0, 1, 2, 3, 0, 0, 0, 0], 0, 0b0011),
            PicotronPattern::new(
                [0, 1, 2, 3, 0, 0, 0, 0],
                PicotronPattern::LOOP_START,
                0b0011
            ),
            PicotronPattern::new([2, 3, 2, 3, 0, 0, 0, 0], PicotronPattern::LOOP_BACK, 0b0011),
        ]
    );
    assert_eq!(image.pattern(3), PicotronPattern::new([0; 8], 0, 0));
}

#[test]
fn demented_mario_tracks_keep_the_carts_speed_15_over_64_rows() {
    let image = demented_mario();

    for index in 0..4 {
        let track = image.track(index);
        assert_eq!((track.row_count, track.speed), (64, 15), "track {index}");
        assert_eq!((track.loop_start, track.loop_end), (0, 0), "track {index}");
    }
    assert_eq!(image.track(4).speed, 16);
}

#[test]
fn demented_mario_notes_sit_24_semitones_up_with_volumes_times_8() {
    let track = demented_mario().track(0);

    let empty = PicotronRow::EMPTY;
    let note = |pitch, instrument| PicotronRow {
        pitch,
        instrument,
        volume: 3 * 8,
        effect: 0,
        parameter: 0,
    };
    let silent = PicotronRow {
        pitch: empty,
        instrument: empty,
        volume: empty,
        effect: 0,
        parameter: 0,
    };
    assert_eq!(
        track.rows[..5],
        [
            note(5 + 24, 1),
            silent,
            silent,
            note(5 + 24, 1),
            note(9 + 24, 1)
        ]
    );
}

#[test]
fn a_music_file_names_its_instruments() {
    let image = demented_mario();

    assert_eq!(image.instrument(0).name(), "triangle");
    assert_eq!(image.instrument(1).name(), "tilted saw");
}

#[test]
fn a_music_image_round_trips_its_patterns_tracks_and_instruments() {
    let mut image = demented_mario();
    let pattern = PicotronPattern::new([4, 5, 6, 7, 0, 0, 0, 0], PicotronPattern::STOP, 0b1111);
    let mut track = image.track(1);
    track.speed = 9;
    track.loop_start = 4;
    track.loop_end = 12;
    track.rows[63] = PicotronRow {
        pitch: 60,
        instrument: 7,
        volume: 0x40,
        effect: b'v',
        parameter: 0,
    };
    let mut instrument = image.instrument(0);
    instrument.set_name("organ");

    image.set_pattern(5, pattern);
    image.set_track(9, &track);
    image.set_instrument(12, &instrument);
    let read = MusicImage::from_music_file(&image.to_music_file("pod,revision=0")).unwrap();

    assert_eq!(read.pattern(5), pattern);
    assert_eq!(read.track(9), track);
    assert_eq!(read.instrument(12).name(), "organ");
    assert_eq!(read, image);
}

#[test]
fn replacing_a_music_file_keeps_every_other_section_byte_for_byte() {
    let mut cart = PicotronCart::read(PICOTUNES).unwrap();
    let mut image = demented_mario();
    image.set_pattern(0, PicotronPattern::new([0; 8], PicotronPattern::STOP, 1));

    cart.set_section(Section::binary(
        "sfx/1_demented_mario.sfx",
        &image.to_music_file("pod,revision=19"),
    ));
    cart.set_section(Section::binary(
        "sfx/12_new.sfx",
        &image.to_music_file("pod"),
    ));
    let written = PicotronCart::read(&cart.write()).unwrap();

    let original = PicotronCart::read(PICOTUNES).unwrap();
    for section in original.sections() {
        if section.path() != "sfx/1_demented_mario.sfx" {
            assert_eq!(written.section(section.path()), Some(section));
        }
    }
    let replaced = written
        .section("sfx/1_demented_mario.sfx")
        .unwrap()
        .file()
        .unwrap();
    assert_eq!(MusicImage::from_music_file(&replaced).unwrap(), image);
    assert_eq!(written.sections().last().unwrap().path(), "sfx/12_new.sfx");
    assert!(cart.write().ends_with(b":: [eoc]\n"));
}

#[test]
fn removing_a_music_file_keeps_every_other_section() {
    let mut cart = PicotronCart::read(PICOTUNES).unwrap();

    cart.remove_section("sfx/9_evil.sfx");

    let written = PicotronCart::read(&cart.write()).unwrap();
    assert_eq!(written.section("sfx/9_evil.sfx"), None);
    assert_eq!(written.sections().len(), 22);
}

fn picotrons_blank_music_file() -> MusicImage {
    let cart = PicotronCart::read(PICOTUNES).unwrap();
    let file = cart.section("sfx/0.sfx").unwrap().file().unwrap();
    MusicImage::from_music_file(&file).unwrap()
}

#[test]
fn a_blank_music_image_starts_with_the_header_picotron_writes() {
    let blank = MusicImage::blank();

    assert_eq!(blank.bytes().len(), MUSIC_IMAGE_BYTES);
    assert_eq!(
        blank.bytes()[..0x100],
        picotrons_blank_music_file().bytes()[..0x100]
    );
}

#[test]
fn a_new_track_is_blank_as_picotron_makes_one() {
    assert_eq!(
        PicotronTrack::new(16),
        picotrons_blank_music_file().track(0)
    );
}

fn folders(cart: &PicotronCart) -> Vec<&str> {
    cart.sections()
        .iter()
        .map(Section::path)
        .filter(|path| path.ends_with('/'))
        .collect()
}

#[test]
fn a_new_picotron_cart_holds_the_header_folders_and_empty_main_lua_picotron_writes() {
    let bytes = PicotronCart::new_cart_bytes();
    let new = PicotronCart::read(&bytes).unwrap();
    let saved = PicotronCart::read(PICOTUNES).unwrap();

    assert_eq!(folders(&new), folders(&saved));
    assert_eq!(new.section("main.lua"), saved.section("main.lua"));
    let paths: Vec<&str> = new.sections().iter().map(Section::path).collect();
    assert_eq!(paths, ["gfx/", "map/", "sfx/", "main.lua"]);
    let preamble = b"picotron cartridge // www.picotron.net\nversion 2\n\n";
    assert!(bytes.starts_with(preamble));
    assert!(PICOTUNES.starts_with(preamble));
    assert!(bytes.ends_with(b":: [eoc]\n"));
}
