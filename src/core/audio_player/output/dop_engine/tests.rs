use super::output_to_keep;

const DAC: &str = "YULONG Audio DSD DAC OT";

#[test]
fn keeps_engine_dac_without_choice() {
    assert_eq!(output_to_keep(None, Some(DAC.into())).as_deref(), Some(DAC));
}

#[test]
fn chosen_output_wins_over_engine() {
    assert_eq!(output_to_keep(Some("Fosi Audio K7".into()), Some(DAC.into())).as_deref(), Some("Fosi Audio K7"));
}

#[test]
fn follows_system_output_without_engine() {
    assert_eq!(output_to_keep(None, None), None);
}
