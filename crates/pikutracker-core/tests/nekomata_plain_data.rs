mod nekomata_support;
mod picotron_support;
mod support;

use nekomata_support::instrument::{Plays, SamplePlay, read_instrument};
use nekomata_support::plain_data::{Value, read};
use nekomata_support::song::read_song;

const SONG: &str = r#"
-- a comment
return {
  bpm = 112.5,
  instruments = { lead = require("instruments.lead") },
  phrases = {
    ["01"] = {
      steps_per_beat = 4,
      instrument = "lead",
      steps = { "A2", "-", { note = "C3", volume = 0.5 }, "&" },
    },
  },
  chains = { verse = { "01", { phrase = "01", transpose = -5 } } },
  rows = { { "verse", false, loop_start = true } },
}
"#;

#[test]
fn the_reader_reads_a_song_the_nekomata_editor_writes() {
    let song = read_song(SONG).unwrap();

    assert_eq!(song.bpm, 112.5);
    assert_eq!(song.instruments["lead"], "lead");
    assert_eq!(song.phrases["01"].steps.len(), 4);
    assert_eq!(song.chains["verse"][1].transpose, -5);
    assert!(song.rows[0].loop_start);
    assert_eq!(song.cell(0, 1), None);
}

#[test]
fn the_reader_refuses_what_is_not_plain_data() {
    for text in [
        "return { bpm = 1 + 2 }",
        "return { bpm = nil }",
        "local t = {} return t",
        "return { bpm = 1, bpm = 2 }",
        "return { bpm = math.huge }",
        "return { model = synth.SAWTOOTH }",
        "return { x = require(\"songs.other\") }",
        "return { x = \"a\" .. \"b\" }",
        "return 4",
    ] {
        assert!(read(text).is_err(), "{text}");
    }
}

#[test]
fn the_reader_refuses_a_loop_field_anywhere() {
    assert!(read("return { loop = true }").is_err());
    assert!(read("return { rows = { { \"a\", loop = 1 } } }").is_err());
}

#[test]
fn the_reader_refuses_a_song_the_nekomata_editor_would_open_read_only() {
    for text in [
        "return { tempo = 120, rows = {} }",
        "return { phrases = { TooLongName = { instrument = \"x\", steps = { \"C4\" } } } }",
        "return { instruments = { x = require(\"instruments.x\") }, phrases = { a = { instrument = \"x\", steps = { { note = \"C4\", slide = 1 } } } }, chains = { c = { \"a\" } }, rows = { { \"c\" } } }",
        "return { instruments = { x = require(\"instruments.x\") }, phrases = { a = { instrument = \"x\", steps = { \"C4\" } } }, chains = { c = { \"a\" } }, rows = { { \"nope\" } } }",
        "return { instruments = { x = require(\"instruments.x\") }, phrases = { a = { steps = { \"C4\" } } }, chains = { c = { \"a\" } }, rows = { { \"c\" } } }",
        "return { rows = {} }",
    ] {
        assert!(read_song(text).is_err(), "{text}");
    }
}

#[test]
fn the_reader_reads_an_instrument_on_a_synth_model_and_refuses_unknown_keys() {
    assert_eq!(
        read_instrument("return { model = synth.FM2, timbre = 0 }")
            .unwrap()
            .only_part()
            .plays,
        Plays::Model("FM2".to_owned())
    );
    assert!(read_instrument("return { model = synth.VA, wobble = 1 }").is_err());
    assert_eq!(
        read("return { x = -0x1F }").unwrap().get("x"),
        Some(&Value::Number(-31.0))
    );
}

#[test]
fn the_reader_reads_an_instrument_on_a_sample() {
    let instrument = read_instrument(
        "return { sample = \"song_kit\", play_mode = synth.FORWARD_LOOP, slices = 88, \
         loop_start = 0.5, amp = 2, volume = 0.5 }",
    )
    .unwrap();

    assert_eq!(instrument.level(), 1.0);
    assert_eq!(
        instrument.only_sample(),
        &SamplePlay {
            name: "song_kit".to_owned(),
            play_mode: "FORWARD_LOOP".to_owned(),
            start: 0.0,
            loop_start: 0.5,
            length: 1.0,
            slices: Some(88),
        }
    );
}

#[test]
fn the_reader_refuses_a_sample_part_nekomata_would_refuse() {
    for text in [
        "return { sample = \"a\", model = synth.VA }",
        "return { sample = 1 }",
        "return { sample = \"a\" .. \"b\" }",
        "return { sample = \"a\", play_mode = synth.ADSR }",
        "return { sample = \"a\", play_mode = \"FORWARD\" }",
        "return { sample = \"a\", slices = 129 }",
        "return { sample = \"a\", slices = 1.5 }",
        "return { sample = \"a\", length = 2 }",
        "return { sample = \"a\", loop_start = true }",
    ] {
        assert!(read_instrument(text).is_err(), "{text}");
    }
}

#[test]
fn the_reader_refuses_a_command_on_a_kind_of_step_that_cannot_carry_it() {
    for step in [
        r#"{ note = "&", cmd = "PSL06" }"#,
        r#"{ note = "-", cmd2 = "PSL06" }"#,
        r#"{ note = "-", cmd = "PVB44" }"#,
    ] {
        let text = SONG.replace(r#""&" },"#, &format!("{step} }},"));
        assert!(text.contains(step), "{text}");
        assert!(read_song(&text).is_err(), "{step}");
    }
    let held = SONG.replace(r#""&" },"#, r#"{ note = "&", cmd = "PVB44" }, "C3" },"#);
    read_song(&held).unwrap();
}
