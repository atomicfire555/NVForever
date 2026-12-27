//! A line or a topic that a plugin deletes (record flag 0x20) is not said and not offered
//! (dialogue.md §2 "Deleted lines and topics"). The shape is the one a mod leaves of a
//! master's line: the record with no subrecords, so without the conditions that kept the
//! line to one speaker and without a text. Read as a line it was offered by everybody and
//! said nothing [observed: issue #9479, "I want to buy an implant." offered by any actor,
//! chosen, and no line said].

use super::*;

const T_HUB: u32 = 0xC70;
const T_KEPT: u32 = 0xC71;
const T_GONE_LINE: u32 = 0xC72;
const T_GONE_TOPIC: u32 = 0xC73;
const T_MIXED: u32 = 0xC74;
const H_HUB: u32 = 0xC80;
const L_KEPT: u32 = 0xC81;
const L_GONE: u32 = 0xC82;
const L_OF_GONE_TOPIC: u32 = 0xC83;
const L_MIXED_GONE: u32 = 0xC84;
const L_MIXED_KEPT: u32 = 0xC85;
const DELETED: u32 = 0x20;

fn line(id: u32, text: &'static str) -> L {
    L { id, quest: QA, speaker: Some(NPC1), responses: vec![(1, text, 0)], ..L::default() }
}

/// A topic of the player's with its lines as already written records.
fn topic_of(id: u32, edid: &str, flags: u32, lines: &[Vec<u8>]) -> Vec<u8> {
    let s = [sub(b"EDID", z(edid)), sub(b"QSTI", u32b(QA)), sub(b"FULL", z(edid)), sub(b"PNAM", f32b(50.0)), sub(b"DATA", vec![topic_type::TOPIC, 2])];
    [record(b"DIAL", flags, id, &s), group(id.to_le_bytes(), 7, &lines.concat())].concat()
}

fn deleted_fixture() -> Fixture {
    let hub = topic(T_HUB, "DeletedHub", "Ask.", topic_type::TOPIC, 0, 50.0, vec![L { choices: vec![T_GONE_LINE, T_GONE_TOPIC, T_MIXED, T_KEPT], ..line(H_HUB, "Well?") }]);
    let kept = topic_of(T_KEPT, "KeptTopic", 0, &[info(line(L_KEPT, "Still here."))]);
    let gone_line = topic_of(T_GONE_LINE, "GoneLine", 0, &[record(b"INFO", DELETED, L_GONE, &[])]);
    let gone_topic = topic_of(T_GONE_TOPIC, "GoneTopic", DELETED, &[record(b"INFO", DELETED, L_OF_GONE_TOPIC, &[])]);
    let mixed = topic_of(T_MIXED, "MixedTopic", 0, &[record(b"INFO", DELETED, L_MIXED_GONE, &[]), info(line(L_MIXED_KEPT, "The next one."))]);
    let dial = [hub, kept, gone_line, gone_topic, mixed].concat();
    fixture_bytes(&[plugin_bytes(), top(b"DIAL", &dial)].concat())
}

#[test]
fn a_deleted_line_is_not_said_and_its_topic_not_offered() {
    let f = deleted_fixture();
    let mut g = game(&f);
    assert_eq!(g.start_dialogue(actor(), Some(FormId(T_HUB))), Ok(FormId(H_HUB)));
    listen(&mut g);
    assert_eq!(offered(&g), vec![T_MIXED, T_KEPT]);
    let mixed = g.dialogue_choices().iter().find(|c| c.topic.0 == T_MIXED).map(|c| c.info);
    assert_eq!(mixed, Some(FormId(L_MIXED_KEPT)), "the line after the deleted one");
    for gone in [L_GONE, L_OF_GONE_TOPIC, L_MIXED_GONE] {
        assert!(!g.can_say(actor(), Some(FormId::PLAYER_REF), FormId(gone)), "{gone:X}");
    }
}
