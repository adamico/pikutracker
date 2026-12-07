mod support;

use pikutracker_core::cart::Cart;
use pikutracker_core::export::{ExportFailure, SfxOrigin, compile, export};
use pikutracker_core::project::{
    Chain, ChainEntry, ChainId, ChainRowPlace, Claim, PhraseId, Project, SongRowMarks, Step,
};
use support::HEADER;

const SPEED_BYTE: usize = 65;

fn write_phrase(project: &mut Project, id: u8, length: i32, speed: i32) {
    let phrase = project.phrase_mut(PhraseId::new(id));
    phrase.set_length(length);
    phrase.set_speed(speed);
    *phrase.step_mut(0) = Step::new(12, 3, 5, 1).unwrap();
}

fn place(project: &mut Project, row: usize, track: usize, chain: u8, phrase: u8) {
    let mut entries = Chain::default();
    *entries.entry_mut(0) = Some(ChainEntry::new(PhraseId::new(phrase)));
    *project.chain_mut(ChainId::new(chain)) = entries;
    project.set_song_cell(row, track, Some(ChainId::new(chain)));
}

fn three_row_song() -> Project {
    let mut project = Project::new();
    for (row, speed) in [(0, 10), (1, 20), (2, 30)] {
        write_phrase(&mut project, row, 16, speed);
        place(&mut project, usize::from(row), 0, row, row);
    }
    project
}

#[test]
fn a_range_of_song_rows_compiles_to_the_sfx_and_patterns_it_plays() {
    let song = compile(&three_row_song(), 1..=2).unwrap();

    let speeds: Vec<u8> = song.sfx.iter().map(|sfx| sfx.bytes[SPEED_BYTE]).collect();
    assert_eq!(speeds, [20, 30]);
    let channels: Vec<_> = song.patterns.iter().map(|pattern| pattern.sfx).collect();
    assert_eq!(
        channels,
        [[Some(0), None, None, None], [Some(1), None, None, None]]
    );
}

#[test]
fn pattern_flags_come_from_the_marks_inside_the_range() {
    let mut project = three_row_song();
    let loop_start = SongRowMarks {
        loop_start: true,
        ..SongRowMarks::default()
    };
    let loop_back = SongRowMarks {
        loop_back: true,
        ..SongRowMarks::default()
    };
    project.set_song_row_marks(0, loop_start);
    project.set_song_row_marks(2, loop_back);

    let song = compile(&project, 1..=2).unwrap();

    let marks: Vec<_> = song.patterns.iter().map(|pattern| pattern.marks).collect();
    assert_eq!(marks, [SongRowMarks::default(), loop_back]);
}

#[test]
fn each_compiled_sfx_records_the_phrase_transpose_and_steps_it_came_from() {
    let mut project = three_row_song();
    let chain = project.chain_mut(ChainId::new(2));
    chain.entry_mut(0).as_mut().unwrap().set_transpose(-3);

    let song = compile(&project, 2..=2).unwrap();

    assert_eq!(
        song.sfx[0].origins,
        [SfxOrigin {
            phrase: PhraseId::new(2),
            transpose: -3,
            steps: 0..16,
            chain_row: ChainRowPlace {
                song_row: 2,
                entry: 0
            },
            track: 0,
        }]
    );
}

#[test]
fn a_shared_sfx_keeps_every_origin() {
    let mut project = three_row_song();
    place(&mut project, 1, 2, 4, 0);

    let song = compile(&project, 0..=1).unwrap();

    let at = |song_row, track| SfxOrigin {
        phrase: PhraseId::new(0),
        transpose: 0,
        steps: 0..16,
        chain_row: ChainRowPlace { song_row, entry: 0 },
        track,
    };
    assert_eq!(song.sfx.len(), 2);
    assert_eq!(song.sfx[0].origins, [at(0, 0), at(1, 2)]);
    assert_eq!(song.patterns[1].sfx, [Some(1), None, Some(0), None]);
}

#[test]
fn a_note_out_of_range_is_refused_only_inside_the_range() {
    let mut project = three_row_song();
    for chain in [0, 2] {
        let chain = project.chain_mut(ChainId::new(chain));
        chain.entry_mut(0).as_mut().unwrap().set_transpose(60);
    }

    let failures = compile(&project, 1..=2).unwrap_err();

    assert_eq!(
        failures,
        [ExportFailure::NoteOutOfRange {
            phrase: 2,
            step: 0,
            track: 0,
            song_row: 2,
            chain_row: 0,
        }]
    );
}

#[test]
fn a_range_that_plays_nothing_is_refused() {
    let failures = compile(&three_row_song(), 3..=5).unwrap_err();

    assert_eq!(failures, [ExportFailure::EmptySong]);
}

#[test]
fn a_range_needing_more_than_64_sfx_or_patterns_is_refused() {
    let mut project = Project::new();
    for row in 0..65u8 {
        write_phrase(&mut project, row, 16, i32::from(row) + 1);
        place(&mut project, usize::from(row), 0, row, row);
    }

    assert!(compile(&project, 1..=64).is_ok());
    assert_eq!(
        compile(&project, 0..=64).unwrap_err(),
        [
            ExportFailure::TooManySfx { needed: 65 },
            ExportFailure::TooManyPatterns { needed: 65 },
        ]
    );
}

#[test]
fn the_whole_song_compiles_to_what_cart_export_writes() {
    let project = three_row_song();
    let claim = Claim {
        sfx: vec![8, 9, 10],
        first_and_last_pattern: Some((0, 2)),
    };
    let blank_cart = format!("{HEADER}__lua__\nprint(1)\n").into_bytes();
    let exported = export(&project, &claim, &blank_cart).unwrap();
    let cart = Cart::read(&exported.cart_bytes).unwrap();

    let song = compile(&project, 0..=2).unwrap();

    let compiled: Vec<_> = song.sfx.iter().map(|sfx| sfx.bytes).collect();
    let written: Vec<_> = [8, 9, 10].map(|slot| *cart.sfx_bytes(slot)).to_vec();
    assert_eq!(compiled, written);
}
