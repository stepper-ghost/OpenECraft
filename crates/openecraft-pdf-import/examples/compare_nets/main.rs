//! Measures the import of a PDF file against the project it was printed from, page by page in the same order:
//! `compare_nets <plan.pdf> <plan.sep|plan.zw1|plan.qet> [--list]`. `--list` names each connection that is missing or wrong.
mod compare;

use compare::{compare, Count, Names};

fn line(name: &str, c: Count) {
    println!("{name:<24}{:>8}{:>8}{:>8}{:>9}", c.right + c.missing, c.right, c.missing, c.wrong);
}

fn names(what: &str, n: Names) {
    println!("{what:<24}{:>8}{:>8}{:>8}{:>9}", n.right + n.missing + n.wrong, n.right, n.missing, n.wrong);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (list, files): (Vec<&String>, Vec<&String>) = args.iter().partition(|a| *a == "--list");
    let [pdf, solution] = files[..] else {
        eprintln!("compare_nets <plan.pdf> <plan.sep|plan.zw1|plan.qet> [--list]");
        std::process::exit(2);
    };
    let read = |file: &str| std::fs::read(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let got = openecraft_pdf_import::read(&read(pdf), "").unwrap();
    let data = read(solution);
    let solution = if solution.to_lowercase().ends_with(".zw1") { openecraft_eplan::import::read(&data, "") } else if solution.to_lowercase().ends_with(".qet") { openecraft_qet::read(&data, "") } else { openecraft_see::read(&data, "") }.unwrap();
    let r = compare(&solution, &got).unwrap_or_else(|e| {
        println!("Nothing compared: {e}");
        std::process::exit(1);
    });
    println!("PDF = {:.4} x solution + ({:.2}, {:.2}) mm", r.fit.scale, r.fit.offset.0, r.fit.offset.1);
    println!("{:<24}{:>8}{:>8}{:>8}{:>9}", "Connections", "all", "right", "missing", "wrong");
    for (k, p) in r.pages.iter().enumerate() {
        match p.count {
            Some(c) => line(&format!("page {}", k + 1), c),
            None => println!("page {:<19}not compared: {:.0} % of its wires are on lines of the PDF, {} connections", k + 1, p.on_lines * 100.0, p.connections),
        }
    }
    line("on the sheets", r.sheets);
    line("in the whole plan", r.plan);
    println!("Of the wrong ones on the sheets between the points of one element: {}", r.within_symbol);
    println!("Connections of the import without a wire, on top of another net: {}", r.without_wire);
    println!("NOT COMPARED: {} of {} pages with {} connections, {} of these on pages without a conductor", r.left.pages, r.pages.len(), r.left.connections, r.left.without_wire);
    let of_pdf: Vec<String> = r.left.of_pdf.iter().map(|(p, n)| if *n > 0 { format!("{p} ({n} wires)") } else { p.to_string() }).collect();
    println!("Pages of the PDF without a page of the solution: {}{}{}", of_pdf.len(), if of_pdf.is_empty() { "" } else { ": " }, of_pdf.join(", "));
    println!("Wires of the solution: {}, recognised {}; wires of the import that are none there {}", r.wires, r.wires_found, r.wires_unknown);
    println!("Points of the solution: {}, found {}, without a point but with the end of a wire {}", r.points, r.found, r.wire_only);
    println!("Points of the PDF the solution does not have: {}, joined with others {}, with points of the solution {} (neither right nor wrong)", r.unknown, r.unknown_joined, r.unknown_with_known);
    println!("Table of the solution against its own drawing: {} missing, {} wrong", r.table.missing, r.table.wrong);
    println!("{:<24}{:>8}{:>8}{:>8}{:>9}", "Names", "all", "right", "missing", "wrong");
    names("device tags", r.tags);
    names("terminal tags", r.strips);
    names("terminal numbers", r.numbers);
    names("connection points", r.pins);
    names("interruptions", r.interruptions);
    names("kinds of symbols", r.functions);
    if !list.is_empty() {
        for l in &r.list {
            println!("{l}");
        }
    }
}
