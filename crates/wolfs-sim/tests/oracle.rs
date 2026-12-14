//! Oracle test: replays every scenario of crates/wolfs-sim/tests/oracle/*.json (written by the TypeScript original,
//! tests/port/exportOracle.test.ts) through the Rust sim and compares the canonical world fingerprint after every
//! tick. On the first mismatch it prints the tick and writes the Rust canonical string to
//! /tmp/oracle-rust-<scenario>-<tick>.txt; `ORACLE_DUMP=<scenario>:<tick> npx vitest run
//! tests/port/exportOracle.test.ts` writes the TypeScript one to /tmp/oracle-ts-<scenario>-<tick>.txt for a diff.
//!
//! One scenario alone: `ORACLE_ONLY=<scenario> cargo test --test oracle -- --ignored`.

mod oracle_support;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use oracle_support::{canonical, fnv1a};
use serde_json::Value;
use wolfs_sim::level::data::{boss_arena_level, level_1, test_level};
use wolfs_sim::level::parse_level;
use wolfs_sim::sim::{Command, Loadout, ORDER_IDS, SquadAdvice, WeaponId, create_world, step, take_events};

fn weapon(name: &str) -> WeaponId {
    match name {
        "knife" => WeaponId::Knife,
        "pistol" => WeaponId::Pistol,
        "lmg" => WeaponId::Lmg,
        "hmg" => WeaponId::Hmg,
        other => panic!("unknown weapon {other}"),
    }
}

fn num(s: &str) -> f64 {
    s.parse::<f64>().unwrap_or_else(|_| panic!("bad number {s:?}"))
}

/// Decodes `forward,strafe,turn,flags[,select,cycle]` (flags: 1 fire, 2 firePressed, 4 use).
fn decode_command(s: &str) -> Command {
    let f: Vec<&str> = s.split(',').collect();
    let flags: u8 = f[3].parse().unwrap();
    let mut cmd = Command {
        forward: f[0].parse().unwrap(),
        strafe: f[1].parse().unwrap(),
        turn: num(f[2]),
        fire: flags & 1 != 0,
        fire_pressed: flags & 2 != 0,
        use_: flags & 4 != 0,
        ..Command::default()
    };
    if f.len() > 4 {
        if !f[4].is_empty() {
            cmd.select = Some(weapon(f[4]));
        }
        if !f[5].is_empty() {
            cmd.cycle = Some(f[5].parse().unwrap());
        }
    }
    cmd
}

/// Decodes `squad;w_hold;...;w_raiseAlarm;a0;a1;a2` (or `...;~` for an invalid aggression).
fn decode_advice(s: &str) -> SquadAdvice {
    let f: Vec<&str> = s.split(';').collect();
    let mut order = [0.0; 6];
    for (i, w) in order.iter_mut().enumerate().take(ORDER_IDS.len()) {
        *w = num(f[1 + i]);
    }
    let aggression = if f[7] == "~" { None } else { Some([num(f[7]), num(f[8]), num(f[9])]) };
    SquadAdvice { squad: f[0].parse().unwrap(), order, aggression }
}

/// Expands the run-length encoding (`cmd@count`).
fn commands(v: &Value) -> Vec<Command> {
    let mut out = Vec::new();
    for item in v.as_array().unwrap() {
        let s = item.as_str().unwrap();
        let (cmd, count) = match s.rsplit_once('@') {
            Some((c, k)) => (c, k.parse::<usize>().unwrap()),
            None => (s, 1),
        };
        let decoded = decode_command(cmd);
        out.extend(std::iter::repeat_n(decoded, count));
    }
    out
}

fn dump(name: &str, tick: usize, text: &str) -> PathBuf {
    let path = PathBuf::from(format!("/tmp/oracle-rust-{name}-{tick}.txt"));
    let _ = std::fs::write(&path, format!("{text}\n"));
    path
}

/// Replays one fixture; returns an error message at the first diverging tick.
fn replay(path: &Path) -> Result<usize, String> {
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let name = file["name"].as_str().unwrap().to_string();
    let source = match file["level"].as_str().unwrap() {
        "level1" => level_1(),
        "test" => test_level(),
        "bossArena" => boss_arena_level(),
        other => panic!("unknown level {other}"),
    };
    let lo = &file["loadout"];
    let loadout = Loadout {
        health: lo["health"].as_i64().unwrap() as i32,
        ammo: lo["ammo"].as_i64().unwrap() as i32,
        weapons: lo["weapons"].as_array().unwrap().iter().map(|w| weapon(w.as_str().unwrap())).collect(),
        current: weapon(lo["current"].as_str().unwrap()),
    };
    let seed = file["seed"].as_u64().unwrap() as u32;
    let mut world = create_world(Rc::new(parse_level(source).unwrap()), seed, &loadout);
    world.player.god = file["god"].as_bool().unwrap();

    let initial = canonical(&world, &[]);
    if fnv1a(&initial) != file["initial"].as_str().unwrap() {
        let p = dump(&name, 0, &initial);
        return Err(format!("{name}: fresh world differs (tick 0); Rust string in {}", p.display()));
    }

    let mut cmds = commands(&file["commands"]);
    if let Some(advice) = file["advice"].as_object() {
        for (tick, list) in advice {
            let i: usize = tick.parse().unwrap();
            cmds[i].tactics = list.as_array().unwrap().iter().map(|a| decode_advice(a.as_str().unwrap())).collect();
        }
    }
    let prints = file["fingerprints"].as_str().unwrap();
    assert_eq!(prints.len(), cmds.len() * 8, "{name}: one fingerprint per command");
    for (i, cmd) in cmds.iter().enumerate() {
        step(&mut world, cmd);
        let events = take_events(&mut world);
        let text = canonical(&world, &events);
        let want = &prints[i * 8..i * 8 + 8];
        if fnv1a(&text) != want {
            let tick = i + 1;
            let p = dump(&name, tick, &text);
            return Err(format!(
                "{name}: diverges after {tick} steps; Rust string in {}; get the TS one with ORACLE_DUMP={name}:{tick} npx vitest run tests/port/exportOracle.test.ts\n{text}",
                p.display()
            ));
        }
    }
    Ok(cmds.len())
}

fn fixtures() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/oracle");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    files
}

#[test]
fn fixtures_decode() {
    let files = fixtures();
    assert!(files.len() >= 8, "oracle fixtures missing: run WRITE_ORACLE=1 npx vitest run tests/port/exportOracle.test.ts");
    for path in files {
        let file: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let cmds = commands(&file["commands"]);
        assert_eq!(file["fingerprints"].as_str().unwrap().len(), cmds.len() * 8, "{}", path.display());
    }
    // The command and advice formats round-trip exactly.
    let c = decode_command("1,-1,-0.012345678901234567,7,hmg,-1");
    assert_eq!((c.forward, c.strafe, c.fire, c.fire_pressed, c.use_), (1, -1, true, true, true));
    assert_eq!(c.turn, -0.012345678901234567);
    assert_eq!((c.select, c.cycle), (Some(WeaponId::Hmg), Some(-1)));
    let a = decode_advice("3;0.2;0.5;0.3;0;0;0;0.2;0.5;0.3");
    assert_eq!(a.squad, 3);
    assert_eq!(a.order, [0.2, 0.5, 0.3, 0.0, 0.0, 0.0]);
    assert_eq!(a.aggression, Some([0.2, 0.5, 0.3]));
    assert_eq!(decode_advice("0;1;0;0;0;0;0;~").aggression, None);
}

#[test]
#[ignore = "needs sim-core and ai"]
fn rust_sim_matches_the_typescript_original_tick_by_tick() {
    let only = std::env::var("ORACLE_ONLY").ok();
    let mut failures = Vec::new();
    for path in fixtures() {
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        if only.as_ref().is_some_and(|o| *o != stem) {
            continue;
        }
        match replay(&path) {
            Ok(ticks) => eprintln!("oracle {stem}: {ticks} ticks identical"),
            Err(e) => failures.push(e),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
