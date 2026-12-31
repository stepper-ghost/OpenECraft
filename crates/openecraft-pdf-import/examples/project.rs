//! Prints what stands in the project a PDF file becomes: `project <plan.pdf>`. Each device with its functions, each strip with
//! its terminals in the order of the plan, each interruption with its partners and each macro with its connections.
use openecraft_core::symbols::Func;
use std::collections::{BTreeMap, BTreeSet};

fn main() {
    let Some(file) = std::env::args().nth(1) else {
        eprintln!("project <plan.pdf>");
        std::process::exit(2);
    };
    let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let src = openecraft_pdf_import::read(&bytes, "").unwrap();
    let (mut prj, _) = openecraft_import::output::project(&src).unwrap();
    let macros = openecraft_pdf_import::assemblies::keep(&mut prj, &src);
    let symbols = prj.symbol_table();
    let mut devices: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut leads: BTreeMap<&str, usize> = BTreeMap::new();
    let mut strips: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut goes_on: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut untagged: BTreeMap<usize, usize> = BTreeMap::new();
    for (k, page) in prj.pages.iter().enumerate() {
        for s in &page.symbols {
            let Some(def) = symbols.get(&s.sym) else {
                println!("page {}: no symbol {}", k + 1, s.sym);
                continue;
            };
            let func = s.func(&def);
            match func {
                Func::Interruption => goes_on.entry(&s.label).or_default().push(k + 1),
                Func::Terminal => strips.entry(&s.tag).or_default().push(format!("{}@{}", s.label, k + 1)),
                _ if s.tag.is_empty() => *untagged.entry(k + 1).or_default() += 1,
                _ => {
                    *leads.entry(&s.tag).or_default() += usize::from(matches!(func, Func::Main { .. }));
                    devices.entry(&s.tag).or_default().push(format!("page {} {func:?} {} {:?}", k + 1, s.sym, s.pins));
                }
            }
        }
    }
    println!("DEVICES {}", devices.len());
    for (tag, functions) in &devices {
        println!("{tag}: {} functions, {} main", functions.len(), leads.get(tag).copied().unwrap_or_default());
        functions.iter().for_each(|f| println!("    {f}"));
    }
    println!("STRIPS {}", strips.len());
    for (tag, terminals) in &strips {
        println!("{tag}: {}", terminals.join(" "));
    }
    println!("INTERRUPTIONS {}", goes_on.values().map(Vec::len).sum::<usize>());
    for (name, pages) in &goes_on {
        println!("{}: pages {pages:?}", if name.is_empty() { "(no partner)" } else { *name });
    }
    println!("MACROS {macros}");
    for m in &prj.component_classes {
        println!("{} | {} | {} symbols, {} wires", m.name, m.description, m.clip.symbols.len(), m.clip.wires.len());
        for s in &m.clip.symbols {
            println!("    {} {} {:?}", s.tag, s.sym, s.pins);
        }
    }
    let definitions: BTreeSet<&str> = prj.pages.iter().flat_map(|p| &p.symbols).map(|s| s.sym.as_str()).collect();
    println!("SYMBOLS {} drawn in {} ways, without a tag by page {untagged:?}", prj.pages.iter().map(|p| p.symbols.len()).sum::<usize>(), definitions.len());
}
