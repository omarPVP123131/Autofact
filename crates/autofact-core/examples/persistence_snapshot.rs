//! Synthetic compatibility/error corpus for parser refactors. No personal saves.
use autofact_core::World;
use std::{fmt::Write, fs, path::PathBuf};
fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("explicit new output file"));
    assert!(!out.exists(), "never overwrite baseline evidence");
    let mut demo = World::demo();
    for _ in 0..160 {
        demo.step(0.05);
    }
    let sources = [
        demo.save_to_string(),
        World::starter_with_seed(4127).save_to_string(),
    ];
    let mut cases = vec![
        String::new(),
        "# comment\n".into(),
        "# Autofact save v1\nMINER 0 0 0.5 ore\nBELT 1 0 E ore 0.5\nSILO 2 0 7\n".into(),
        "# Autofact save v9\nVEIN 4 4 ore\n".into(),
    ];
    for source in &sources {
        cases.push(source.clone());
        for version in 1..=11 {
            cases.push(source.replace("save v11", &format!("save v{version}")));
        }
        let mut tags = std::collections::BTreeSet::new();
        for line in source.lines().filter(|l| !l.starts_with('#')) {
            let tokens: Vec<_> = line.split_whitespace().collect();
            if !tags.insert(tokens[0]) {
                continue;
            }
            cases.push(format!("{line}\n"));
            for i in 1..tokens.len() {
                let mut invalid = tokens.clone();
                invalid[i] = "INVALID";
                cases.push(format!("# Autofact save v11\n{}\n", invalid.join(" ")));
            }
            cases.push(format!("{}\n", tokens[..tokens.len() - 1].join(" ")));
        }
        cases.push(format!("{source}\nUNKNOWN 1 2\n"));
    }
    cases.extend(
        [
            "PLANET invalid 1\n",
            "PLANET 1234 invalid\n",
            "CONFIG require_power invalid\n",
            "DEPOT 0 0 E send none 8 0 0\nTRUCK x\n",
            "TRUCK\n",
            "CRAFT_FLAGS 99 1\n",
            "HAND_CRAFT -1 nope:2\n",
            "LAB_PROJECT 0 0 unknown\n",
            "STANDBY 100 100\n",
            "SILO 2 0 7 9\n",
            "SILO2 2 0 7 9\n",
            "BELT 0 0 Z none 0\n",
            "# Autofact save v11\nPOD_LAB 2 3\n",
            "MINER 0 0 NaN ore\n",
        ]
        .into_iter()
        .map(str::to_string),
    );
    let mut report = String::new();
    for (i, data) in cases.iter().enumerate() {
        let mut world = World::demo();
        let before = world.save_to_string();
        let result = world.load_from_str(data);
        if result.is_err() {
            assert_eq!(
                before,
                world.save_to_string(),
                "failed load must be atomic: {i}"
            );
        }
        writeln!(
            report,
            "CASE {i}\nINPUT {data:?}\nRESULT {result:?}\n{}",
            world.save_to_string()
        )
        .unwrap();
        if result.is_ok() {
            for _ in 0..12 {
                world.step(0.05);
            }
            writeln!(report, "AFTER_TICKS\n{}", world.save_to_string()).unwrap();
        }
    }
    fs::write(out, report).unwrap();
    println!(
        "{} synthetic persistence cases: result/error/state and post-load ticks",
        cases.len()
    );
}
