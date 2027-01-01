use super::*;

/// A semicircle made of two quarter-circle curves.
fn half(s: &mut Sheet, c: (f64, f64), r: f64, vertical: bool) {
    let point = |x: f64, y: f64| {
        let (x, y) = if vertical { (y, x) } else { (x, y) };
        format!("{:.4} {:.4}", (c.0 + r * x) * MM, (HEIGHT - c.1 - r * y) * MM)
    };
    let k = 0.5523;
    s.0 += &format!("{} m {} {} {} c {} {} {} c S\n", point(-1.0, 0.0), point(-1.0, k), point(-k, 1.0), point(0.0, 1.0), point(k, 1.0), point(1.0, k), point(1.0, 0.0));
}

fn paired_contacts(left: bool, incomplete: bool, reference: bool) -> Vec<String> {
    let mut s = circuit();
    s.0 = s.0.replace("(-", "(");
    for x in [220.0, 226.0, 252.0, 258.0] {
        s.line((x, 30.0), (x, 80.0)).line((x, 92.0), (x, 145.0));
    }
    for (x, name) in [(220.0, "KM4"), (252.0, "KM5")] {
        s.text((x + 7.0, 80.0), "3").text((x + 7.0, 82.5), "L2");
        for a in [x, x + 6.0] {
            s.0 += &format!("{:.4} {:.4} m {:.4} {:.4} l {:.4} {:.4} l S\n",
                (a - 1.5) * MM, (HEIGHT - 83.0) * MM, a * MM, (HEIGHT - 89.0) * MM, a * MM, (HEIGHT - 92.0) * MM);
        }
        for a in [x, x + 6.0] {
            s.line((a, 80.0), (a, 83.0));
            half(&mut s, (a, 82.4), -0.75, true);
        }
        s.text((x + 1.0, 80.0), "1").text((x + 1.0, 82.5), "L1");
        s.text((x + 1.0, 92.0), "2").text((x + 1.0, 94.5), "T1");
        s.text((x + 7.0, 92.0), "4").text((x + 7.0, 94.5), if incomplete { "T3" } else { "T2" });
        let at = if left { x - 17.0 } else { x + 16.0 };
        s.text((at, 87.0), name);
        if reference {
            s.text((at, 83.0), "(4-C7)");
        }
    }
    let src = read(&file(&[s], None), "").unwrap();
    let mut parts: Vec<_> = src.pages[0].placements.iter().filter(|p| p.at.0 > 210.0).collect();
    parts.sort_by(|a, b| a.at.0.total_cmp(&b.at.0));
    parts.into_iter().map(|p| p.tag.clone()).collect()
}

#[test]
fn the_line_and_load_pairs_identify_both_poles_from_either_side() {
    for left in [false, true] {
        assert_eq!(paired_contacts(left, false, true), ["-KM4", "-KM4", "-KM4", "-KM4", "-KM5", "-KM5", "-KM5", "-KM5"]);
    }
}

#[test]
fn an_unpaired_output_does_not_prove_a_common_contact() {
    for left in [false, true] {
        let without_reference = paired_contacts(left, true, false);
        assert_eq!(without_reference.len(), 8);
        assert_eq!(paired_contacts(left, true, true), without_reference);
    }
}

fn windings(right: bool, core: bool) -> Vec<String> {
    let mut s = circuit();
    s.0 = s.0.replace("(-", "(");
    for x in [220.0, 232.0] {
        s.line((x, 35.0), (x, 80.0)).line((x, 89.0), (x, 135.0));
    }
    for i in 0..4 {
        let x = 221.5 + 3.0 * f64::from(i);
        half(&mut s, (x, 81.5), 1.5, false);
        half(&mut s, (x, 87.5), -1.5, false);
    }
    if core {
        s.0 += "3.5 w\n";
        s.line((220.5, 84.5), (231.5, 84.5));
        s.0 += "0.7 w\n";
    }
    for x in [220.0, 232.0] {
        s.line((x, 80.0), (x, 81.5)).line((x, 87.5), (x, 89.0));
    }
    s.text((if right { 236.0 } else { 210.0 }, 86.9), "TC7");
    let src = read(&file(&[s], None), "").unwrap();
    src.pages[0].placements.iter().filter(|p| p.at.0 > 210.0).map(|p| p.tag.clone()).collect()
}

#[test]
fn the_shared_core_confirms_the_tag_of_both_windings() {
    for right in [true, false] {
        assert_eq!(windings(right, true), ["-TC7", "-TC7"]);
    }
}

#[test]
fn facing_coils_without_a_core_do_not_share_a_tag() {
    for right in [true, false] {
        let names = windings(right, false);
        assert!(names.iter().any(String::is_empty), "{names:?}");
    }
}

#[test]
fn the_function_above_a_repeated_terminal_does_not_name_the_sheet() {
    for x in [220.0, 233.0] {
        let mut s = circuit();
        for y in [235.0, 271.0] {
            s.text((x, y), "=B5").text((x, y + 3.2), "-X9");
        }
        let src = read(&file(&[s], None), "").unwrap();
        assert!(src.pages[0].placements.iter().any(|q| q.tag == "-F1"));
    }
}

#[test]
fn a_separate_title_field_still_gives_the_sheet_its_function() {
    for other in ["-X9", "2"] {
        let mut s = circuit();
        s.text((220.0, 235.0), "=B5").text((220.0, 238.2), "-X9");
        s.text((220.0, 271.0), "=B5").text((240.0, 274.2), other);
        let src = read(&file(&[s], None), "").unwrap();
        assert!(src.pages[0].placements.iter().any(|q| q.tag == "=B5-F1"));
    }
}

fn boxed_tag(inside: bool, mirrored: bool) -> Vec<String> {
    let mut s = circuit();
    for y in [208.0, 266.0] {
        let x = 225.0;
        s.line((x + 10.0, y - 25.0), (x + 10.0, y));
        s.rect((x, y), (20.0, 21.0));
        let at = if !inside && y > 260.0 { x + 24.0 } else if mirrored { x + 10.0 } else { x + 1.0 };
        s.text((at, y + 8.0), "=B5").text((at, y + 11.0), "-A8");
    }
    let src = read(&file(&[s], None), "").unwrap();
    src.pages[0].placements.iter().filter(|p| p.at.0 > 210.0 && p.at.1 > 260.0).map(|p| p.tag.clone()).collect()
}

#[test]
fn the_repeated_designation_is_still_inside_the_box_at_the_foot_of_the_page() {
    for mirrored in [true, false] {
        assert_eq!(boxed_tag(true, mirrored), ["=B5-A8"]);
    }
}

#[test]
fn a_label_outside_the_bottom_box_is_not_its_name() {
    assert_eq!(boxed_tag(false, false), [""]);
}

fn ports(right: bool, matching: bool) -> Vec<String> {
    let mut s = circuit();
    s.0 += "[3 2] 0 d\n";
    s.rect((225.0, 40.0), (120.0, 70.0));
    s.0 += "[] 0 d\n";
    s.text((292.0, 85.0), "-X4");
    for i in 0..3 {
        let x = 265.0 + f64::from(i) * 24.0;
        s.line((x, 108.0), (x, 111.0));
        half(&mut s, (x, 110.0), 1.25, false);
        s.line((x, 111.25), (x, 113.0)).text((x + 1.0, 114.0), &(i + 1).to_string());
    }
    let at = if right { 348.0 } else { 216.0 };
    s.text((at, 73.0), "=B5").text((at, 76.0), "-A8");
    s.text((251.0, 115.0), "=B5").text((251.0, 118.0), if matching { "-A8-X2" } else { "-A9-X2" });
    for i in 0..3 {
        let x = 265.0 + f64::from(i) * 24.0;
        s.line((x, 113.0), (x, 160.0));
    }
    let src = read(&file(&[s], None), "").unwrap();
    src.pages[0].placements.iter().filter(|p| p.at.0 > 240.0).map(|p| p.tag.clone()).collect()
}

#[test]
fn the_connector_designation_confirms_the_device_at_the_outline() {
    for right in [true, false] {
        assert_eq!(ports(right, true), ["=B5-A8", "=B5-A8", "=B5-A8"]);
    }
}

#[test]
fn a_different_connector_prefix_does_not_confirm_the_enclosure() {
    for right in [true, false] {
        assert_eq!(ports(right, false), ["", "", ""]);
    }
}

fn round_motor(right: bool, marked: bool) -> Vec<String> {
    let mut s = circuit();
    s.line((278.0, 30.0), (278.0, 65.0)).line((278.0, 95.0), (278.0, 148.0));
    s.circle((278.0, 80.0), 15.0, "S");
    s.text((277.0, 81.0), if marked { "M" } else { "5" });
    let x = if right { 315.0 } else { 236.0 };
    s.text((x, 79.0), "+B7").text((x, 82.0), "-M5");
    let src = read(&file(&[s], None), "").unwrap();
    src.pages[0].placements.iter().filter(|p| p.at.0 > 240.0).map(|p| p.tag.clone()).collect()
}

#[test]
fn the_location_and_motor_name_belong_to_the_marked_circle() {
    for right in [true, false] {
        assert_eq!(round_motor(right, true), ["+B7-M5"]);
    }
}

#[test]
fn a_distant_tag_is_not_the_name_of_an_arbitrary_circle() {
    for right in [true, false] {
        assert_eq!(round_motor(right, false), [""]);
    }
}
