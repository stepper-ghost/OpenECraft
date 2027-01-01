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
