use super::*;

#[test]
fn event_fields_hold_both_keys() {
    let cases = [
        (Event::Held(Via::Screensaver), "held", "screensaver"),
        (Event::Held(Via::Portal), "held", "portal"),
        (Event::Released(Via::Screensaver), "released", "screensaver"),
        (Event::Released(Via::Portal), "released", "portal"),
        (Event::Failed, "failed", "none"),
        (Event::Off, "off", "none"),
    ];
    for (event, action, via) in cases {
        assert_eq!(
            event.fields(),
            [("action", action), ("via", via)],
            "{event:?}"
        );
    }
}
