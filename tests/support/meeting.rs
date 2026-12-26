// Clean can normalize a spoken time to "10:00 AM". Verify the actual
// appointment, including the time of day, at both stages of the pipeline.
pub fn preserves_meeting(text: &str) -> bool {
    let words = text.to_ascii_lowercase().replace('.', "").replace(',', " ");
    let words = format!(
        " {} ",
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    );
    words.contains(" wednesday ")
        && words.contains(" meeting ")
        && [
            "ten in the morning",
            "10 in the morning",
            "10:00 in the morning",
            "10 am",
            "10am",
            "10:00 am",
            "10:00am",
            "ten am",
        ]
        .iter()
        .any(|time| words.contains(&format!(" at {time} ")))
}

#[test]
fn meeting_time_can_be_formatted_but_not_lost() {
    for (time, expected) in [
        ("at ten in the morning", true),
        ("at 10:00 AM", true),
        ("at 10 a.m.", true),
        ("at 10 PM", false),
        ("at 10:00 amsterdam", false),
        ("at 10:30 AM", false),
        ("and in the morning", false),
        ("at 11 in the morning", false),
    ] {
        assert_eq!(
            preserves_meeting(&format!("Schedule a meeting for Wednesday {time}.")),
            expected
        );
    }
}
