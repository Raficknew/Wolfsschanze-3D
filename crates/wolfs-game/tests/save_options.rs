//! Ports of tests/game/save.test.ts, options.test.ts and optionsTactical.test.ts.

use serde_json::{Value, json};
use wolfs_game::options::*;
use wolfs_game::save::*;
use wolfs_game::store::{FallbackStore, MemoryStore, Store, StoreError};
use wolfs_sim::sim::tuning::AMMO_MAX;
use wolfs_sim::sim::{Loadout, WeaponId};

fn save() -> SaveData {
    SaveData {
        level_index: 1,
        loadout: Loadout {
            health: 73,
            ammo: 41,
            weapons: vec![WeaponId::Knife, WeaponId::Pistol, WeaponId::Lmg],
            current: WeaponId::Lmg,
        },
    }
}

fn save_value() -> Value {
    json!({ "version": 1, "levelIndex": 1, "loadout": { "health": 73, "ammo": 41, "weapons": ["knife", "pistol", "lmg"], "current": "lmg" } })
}

struct Throwing;
impl Store for Throwing {
    fn get(&self, _: &str) -> Result<Option<String>, StoreError> {
        Err(StoreError)
    }
    fn set(&mut self, _: &str, _: &str) -> Result<(), StoreError> {
        Err(StoreError)
    }
}

fn store_with(key: &str, raw: &str) -> MemoryStore {
    let mut s = MemoryStore::new();
    s.set(key, raw).unwrap();
    s
}

#[test]
fn save_roundtrip_and_byte_compatible_json() {
    let mut store = MemoryStore::new();
    write_save(&mut store, &save());
    let raw = store.get("wolfsschanze.save.v1").unwrap().unwrap();
    // What JSON.stringify wrote in the TypeScript game.
    assert_eq!(raw, r#"{"version":1,"levelIndex":1,"loadout":{"health":73,"ammo":41,"weapons":["knife","pistol","lmg"],"current":"lmg"}}"#);
    assert_eq!(load_save(&store, 3), Some(save()));
}

#[test]
fn no_save_and_corrupt_save_return_none() {
    assert_eq!(load_save(&MemoryStore::new(), 3), None);
    for raw in ["", "not json", "{", "null", "[]", "42", "\"save\"", "{}"] {
        assert_eq!(load_save(&store_with(SAVE_KEY, raw), 3), None, "{raw}");
    }
    let mut v = save_value();
    v["version"] = json!(2);
    assert_eq!(load_save(&store_with(SAVE_KEY, &v.to_string()), 3), None);
    let mut v = save_value();
    v["loadout"] = Value::Null;
    assert_eq!(load_save(&store_with(SAVE_KEY, &v.to_string()), 3), None);
    assert_eq!(load_save(&store_with(SAVE_KEY, r#"{"version":1,"levelIndex":0}"#), 3), None);
}

#[test]
fn save_rejects_out_of_range_fields() {
    let set = |path: &[&str], val: Value| {
        let mut v = save_value();
        let mut cur = &mut v;
        for p in &path[..path.len() - 1] {
            cur = &mut cur[*p];
        }
        cur[path[path.len() - 1]] = val;
        v
    };
    let bad: Vec<(&str, Value)> = vec![
        ("levelIndex negative", set(&["levelIndex"], json!(-1))),
        ("levelIndex fractional", set(&["levelIndex"], json!(0.5))),
        ("levelIndex past the last level", set(&["levelIndex"], json!(3))),
        ("levelIndex not a number", set(&["levelIndex"], json!("1"))),
        ("health 0", set(&["loadout", "health"], json!(0))),
        ("health 101", set(&["loadout", "health"], json!(101))),
        ("health fractional", set(&["loadout", "health"], json!(50.5))),
        ("ammo negative", set(&["loadout", "ammo"], json!(-1))),
        ("ammo over AMMO_MAX", set(&["loadout", "ammo"], json!(AMMO_MAX + 1))),
        ("ammo not a number", set(&["loadout", "ammo"], Value::Null)),
        ("unknown weapon", {
            let v = set(&["loadout", "weapons"], json!(["knife", "bazooka"]));
            let mut v = v;
            v["loadout"]["current"] = json!("knife");
            v
        }),
        ("duplicate weapon", {
            let mut v = set(&["loadout", "weapons"], json!(["knife", "knife"]));
            v["loadout"]["current"] = json!("knife");
            v
        }),
        ("weapons not an array", set(&["loadout", "weapons"], json!("knife"))),
        ("current not owned", set(&["loadout", "current"], json!("hmg"))),
        ("current unknown", set(&["loadout", "current"], json!("bazooka"))),
    ];
    for (why, v) in bad {
        assert_eq!(load_save(&store_with(SAVE_KEY, &v.to_string()), 3), None, "{why}");
    }
    let edge = json!({ "version": 1, "levelIndex": 2, "loadout": { "health": 1, "ammo": AMMO_MAX, "weapons": ["knife"], "current": "knife" } });
    let got = load_save(&store_with(SAVE_KEY, &edge.to_string()), 3).unwrap();
    assert_eq!(got.level_index, 2);
    assert_eq!(got.loadout, Loadout { health: 1, ammo: AMMO_MAX, weapons: vec![WeaponId::Knife], current: WeaponId::Knife });
    let mut e2 = edge.clone();
    e2["loadout"]["health"] = json!(100);
    e2["loadout"]["ammo"] = json!(0);
    assert!(load_save(&store_with(SAVE_KEY, &e2.to_string()), 3).is_some());
    // An integral number written with a fraction still counts as an integer, as Number.isInteger says.
    assert!(load_save(&store_with(SAVE_KEY, &save_json(&save()).replace("\"levelIndex\":1", "\"levelIndex\":1.0")), 3).is_some());
}

#[test]
fn clear_save_leaves_no_save_to_load() {
    let mut store = MemoryStore::new();
    write_save(&mut store, &save());
    clear_save(&mut store);
    assert_eq!(load_save(&store, 3), None);
}

#[test]
fn storage_failing_is_tolerated() {
    let mut t = Throwing;
    write_save(&mut t, &save());
    clear_save(&mut t);
    assert_eq!(load_save(&t, 3), None);
}

// ---- FallbackStore (browserStore) ----------------------------------------------------------------------------------

#[test]
fn fallback_store_writes_through() {
    let mut store = FallbackStore::new(Some(MemoryStore::new()));
    write_save(&mut store, &save());
    assert_eq!(load_save(&store, 3), Some(save()));
}

#[test]
fn fallback_store_falls_back_to_memory_when_the_backend_fails() {
    let mut store = FallbackStore::new(Some(Throwing));
    assert_eq!(store.get("missing").unwrap(), None);
    write_save(&mut store, &save());
    assert_eq!(load_save(&store, 3), Some(save()));
}

/// Reads work, writes fail.
struct ReadOnly(MemoryStore);
impl Store for ReadOnly {
    fn get(&self, k: &str) -> Result<Option<String>, StoreError> {
        self.0.get(k)
    }
    fn set(&mut self, _: &str, _: &str) -> Result<(), StoreError> {
        Err(StoreError)
    }
}

#[test]
fn a_failed_write_is_not_shadowed_by_an_older_stored_value() {
    let mut store = FallbackStore::new(Some(ReadOnly(store_with("k", "old"))));
    store.set("k", "new").unwrap();
    assert_eq!(store.get("k").unwrap().as_deref(), Some("new"));
}

#[test]
fn fallback_store_works_without_a_backend() {
    let mut store: FallbackStore<MemoryStore> = FallbackStore::new(None);
    store.set("k", "v").unwrap();
    assert_eq!(store.get("k").unwrap().as_deref(), Some("v"));
}

// ---- Options ---------------------------------------------------------------------------------------------------------

fn opts(gamma: f64, sensitivity: f64, volume: f64) -> Options {
    Options { gamma, sensitivity, volume, tactical_ai: false }
}

#[test]
fn options_clamp_out_of_range() {
    assert_eq!(clamp_options(opts(5.0, -1.0, 2.0)), opts(1.6, 0.2, 1.0));
    assert_eq!(clamp_options(opts(0.0, 9.0, -3.0)), opts(0.6, 3.0, 0.0));
}

#[test]
fn options_default_on_missing_bad_or_wrong_version_data() {
    assert_eq!(load_options(&MemoryStore::new()), DEFAULT_OPTIONS);
    for raw in ["{nope", r#"{"version":2,"gamma":1.2,"sensitivity":2,"volume":0.5}"#, "[1]", "null"] {
        assert_eq!(load_options(&store_with(OPTIONS_KEY, raw)), DEFAULT_OPTIONS, "{raw}");
    }
}

#[test]
fn options_per_field_default_for_nan_missing_or_non_number() {
    assert_eq!(load_options(&store_with(OPTIONS_KEY, r#"{"version":1,"gamma":"x","volume":0.3}"#)), opts(1.0, 1.0, 0.3));
    assert_eq!(
        load_options(&store_with(OPTIONS_KEY, r#"{"version":1,"gamma":1e999,"sensitivity":2,"volume":0.1}"#)),
        opts(1.0, 2.0, 0.1)
    );
}

#[test]
fn options_out_of_range_stored_values_are_clamped() {
    assert_eq!(
        load_options(&store_with(OPTIONS_KEY, r#"{"version":1,"gamma":9,"sensitivity":0,"volume":7}"#)),
        opts(1.6, 0.2, 1.0)
    );
}

#[test]
fn options_round_trip_and_write_the_clamped_value() {
    let mut store = MemoryStore::new();
    save_options(&mut store, opts(1.3, 2.5, 0.4));
    assert_eq!(store.get(OPTIONS_KEY).unwrap().unwrap(), r#"{"version":1,"gamma":1.3,"sensitivity":2.5,"volume":0.4}"#);
    assert_eq!(load_options(&store), opts(1.3, 2.5, 0.4));
    save_options(&mut store, opts(99.0, 1.0, 0.5));
    let v: Value = serde_json::from_str(&store.get(OPTIONS_KEY).unwrap().unwrap()).unwrap();
    assert_eq!(v["gamma"].as_f64(), Some(1.6));
    save_options(&mut store, DEFAULT_OPTIONS);
    assert_eq!(store.get(OPTIONS_KEY).unwrap().unwrap(), r#"{"version":1,"gamma":1,"sensitivity":1,"volume":0.8}"#);
}

#[test]
fn options_never_fail_on_a_failing_store() {
    assert_eq!(load_options(&Throwing), DEFAULT_OPTIONS);
    save_options(&mut Throwing, DEFAULT_OPTIONS);
}

#[test]
fn tactical_ai_toggle_flips_and_saves() {
    const { assert!(!DEFAULT_OPTIONS.tactical_ai) };
    let mut store = MemoryStore::new();
    let on = with_tactical_ai(DEFAULT_OPTIONS, true);
    assert!(on.tactical_ai);
    save_options(&mut store, on);
    assert_eq!(store.get(OPTIONS_KEY).unwrap().unwrap(), r#"{"version":1,"gamma":1,"sensitivity":1,"volume":0.8,"tacticalAi":true}"#);
    assert_eq!(load_options(&store), Options { tactical_ai: true, ..DEFAULT_OPTIONS });
    let off = with_tactical_ai(load_options(&store), false);
    save_options(&mut store, off);
    assert!(!store.get(OPTIONS_KEY).unwrap().unwrap().contains("tacticalAi"));
    assert!(!load_options(&store).tactical_ai);
    for bad in ["false", "\"yes\"", "1", "null", "{}"] {
        let raw = format!(r#"{{"version":1,"gamma":1,"sensitivity":1,"volume":0.8,"tacticalAi":{bad}}}"#);
        assert!(!load_options(&store_with(OPTIONS_KEY, &raw)).tactical_ai, "{bad}");
    }
}

#[test]
fn clamping_keeps_the_toggle() {
    let o = clamp_options(Options { gamma: 9.0, sensitivity: 1.0, volume: 0.5, tactical_ai: true });
    assert_eq!(o, Options { gamma: 1.6, sensitivity: 1.0, volume: 0.5, tactical_ai: true });
}
