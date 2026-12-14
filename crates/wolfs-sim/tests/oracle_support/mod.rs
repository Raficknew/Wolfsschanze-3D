//! Canonical per-tick world fingerprint for the oracle test: the Rust twin of the fingerprint the TypeScript original recorded. Both must
//! build exactly the same string, field for field (see that file for the format).
#![allow(dead_code)]

use wolfs_sim::core::Vec2;
use wolfs_sim::level::{BossId, PickupKind, Tile};
use wolfs_sim::sim::{
    ActiveOrder, Actor, ActorKind, AiState, DoorState, Enemy, KeyKind, Lock, OrderId, SimEvent, Status, WeaponId, World,
};

/// The 16 hex digits of a number's f64 bits.
pub fn n(v: f64) -> String {
    format!("{:016x}", v.to_bits())
}

fn ni(v: impl Into<f64>) -> String {
    n(v.into())
}

fn nu(v: usize) -> String {
    n(v as f64)
}

fn nt(v: i64) -> String {
    n(v as f64)
}

fn b(v: bool) -> &'static str {
    if v { "T" } else { "F" }
}

fn opt<T>(v: Option<T>, f: impl FnOnce(T) -> String) -> String {
    v.map_or_else(|| "~".to_string(), f)
}

fn vec(p: Vec2) -> String {
    format!("({},{})", n(p.x), n(p.y))
}

fn list<T>(xs: &[T], f: impl Fn(&T) -> String) -> String {
    format!("[{}]", xs.iter().map(f).collect::<Vec<_>>().join(";"))
}

pub fn weapon(w: WeaponId) -> &'static str {
    match w {
        WeaponId::Knife => "knife",
        WeaponId::Pistol => "pistol",
        WeaponId::Lmg => "lmg",
        WeaponId::Hmg => "hmg",
    }
}

fn kind(k: ActorKind) -> &'static str {
    match k {
        ActorKind::Guard => "guard",
        ActorKind::Soldier => "soldier",
        ActorKind::Dog => "dog",
        ActorKind::Boss => "boss",
    }
}

fn state(s: AiState) -> &'static str {
    match s {
        AiState::Stand => "stand",
        AiState::Patrol => "patrol",
        AiState::Alerted => "alerted",
        AiState::Chase => "chase",
        AiState::Attack => "attack",
        AiState::RunToAlarm => "runToAlarm",
        AiState::Search => "search",
        AiState::Return => "return",
        AiState::Pain => "pain",
        AiState::Dead => "dead",
    }
}

pub fn order_id(o: OrderId) -> &'static str {
    match o {
        OrderId::Hold => "hold",
        OrderId::Push => "push",
        OrderId::Flank => "flank",
        OrderId::Ambush => "ambush",
        OrderId::FallBack => "fallBack",
        OrderId::RaiseAlarm => "raiseAlarm",
    }
}

fn pickup(k: PickupKind) -> &'static str {
    match k {
        PickupKind::Medkit => "medkit",
        PickupKind::Ration => "ration",
        PickupKind::Ammo => "ammo",
        PickupKind::Lmg => "lmg",
        PickupKind::Hmg => "hmg",
        PickupKind::BrassKey => "brassKey",
        PickupKind::IronKey => "ironKey",
    }
}

fn lock(l: Lock) -> &'static str {
    match l {
        Lock::None => "none",
        Lock::Brass => "brass",
        Lock::Iron => "iron",
    }
}

fn door_state(s: DoorState) -> &'static str {
    match s {
        DoorState::Closed => "closed",
        DoorState::Opening => "opening",
        DoorState::Open => "open",
        DoorState::Closing => "closing",
    }
}

fn status(s: Status) -> &'static str {
    match s {
        Status::Playing => "playing",
        Status::Dead => "dead",
        Status::Complete => "complete",
    }
}

fn tile_char(t: Tile) -> char {
    match t {
        Tile::Empty => '.',
        Tile::Wall => '#',
        Tile::Door => 'D',
        Tile::BrassDoor => 'B',
        Tile::IronDoor => 'I',
        Tile::Pushwall => 'P',
        Tile::Elevator => 'E',
        Tile::AlarmSwitch => 'A',
    }
}

fn actor(a: Actor) -> String {
    match a {
        Actor::Player => "player".into(),
        Actor::Enemy(id) => nu(id),
    }
}

fn order(o: &ActiveOrder) -> String {
    format!(
        "({},{},{},{},{})",
        order_id(o.kind),
        ni(o.aggression),
        opt(o.target, vec),
        opt(o.face, vec),
        nt(o.until)
    )
}

fn enemy(e: &Enemy) -> String {
    let boss = |s: &wolfs_sim::sim::BossState| {
        format!(
            "({},{},{},{},{},{},{},{})",
            ni(s.arena.x0),
            ni(s.arena.y0),
            ni(s.arena.x1),
            ni(s.arena.y1),
            b(s.active),
            nt(s.active_tick),
            ni(s.dogs_owed),
            ni(s.dogs_released)
        )
    };
    [
        nu(e.id),
        kind(e.kind).into(),
        vec(e.pos),
        n(e.angle),
        ni(e.health),
        state(e.state).into(),
        n(e.state_time),
        list(&e.patrol, |p| vec(*p)),
        nu(e.patrol_idx),
        ni(e.patrol_dir),
        list(&e.path, |p| vec(*p)),
        opt(e.last_seen, vec),
        n(e.reaction),
        n(e.cooldown),
        ni(e.shots),
        opt(e.partner, nu),
        opt(e.boss_id, |id| match id {
            BossId::Ratzenhuber => "ratzenhuber".into(),
        }),
        n(e.repath),
        n(e.blocked),
        opt(e.blocked_by, nu),
        n(e.give_way),
        n(e.stall),
        n(e.walk),
        b(e.moved).into(),
        nt(e.last_shot_tick),
        nt(e.death_tick),
        opt(e.run_to, vec),
        opt(e.wander, vec),
        n(e.pause),
        format!("({},{},{})", vec(e.home.pos), n(e.home.angle), list(&e.home.patrol, |p| vec(*p))),
        b(e.return_home).into(),
        ni(e.yields),
        opt(e.owner, nu),
        opt(e.boss.as_ref(), boss),
        opt(e.order.as_ref(), order),
    ]
    .join(",")
}

fn event(ev: &SimEvent) -> String {
    match ev {
        SimEvent::Shot { by, weapon: w, pos } => format!("shot({},{},{})", actor(*by), weapon(*w), vec(*pos)),
        SimEvent::Hit { target, dmg } => format!("hit({},{})", actor(*target), ni(*dmg)),
        SimEvent::Door { x, y, open } => format!("door({},{},{})", ni(*x), ni(*y), b(*open)),
        SimEvent::Locked { key } => {
            format!("locked({})", match key {
                KeyKind::Brass => "brass",
                KeyKind::Iron => "iron",
            })
        }
        SimEvent::Pushwall { x, y } => format!("pushwall({},{})", ni(*x), ni(*y)),
        SimEvent::Pickup { kind: k } => format!("pickup({})", pickup(*k)),
        SimEvent::Alert { enemy } => format!("alert({})", nu(*enemy)),
        SimEvent::Death { enemy } => format!("death({})", nu(*enemy)),
        SimEvent::Bark { enemy } => format!("bark({})", nu(*enemy)),
        SimEvent::Alarm => "alarm".into(),
        SimEvent::AlarmOff => "alarmOff".into(),
        SimEvent::LampBroken { light } => format!("lampBroken({})", nu(*light)),
        SimEvent::BossDown => "bossDown".into(),
        SimEvent::ExitLocked => "exitLocked".into(),
        SimEvent::LevelComplete => "levelComplete".into(),
        SimEvent::PlayerDied => "playerDied".into(),
        SimEvent::OrderChosen { squad, order: o } => format!("orderChosen({},{})", nu(*squad), order_id(*o)),
    }
}

/// The canonical string of `world` after a tick whose drained events are `events`.
pub fn canonical(world: &World, events: &[SimEvent]) -> String {
    let p = &world.player;
    let player = [
        vec(p.pos),
        n(p.angle),
        ni(p.health),
        ni(p.ammo),
        format!("({})", p.weapons.iter().map(|w| weapon(*w)).collect::<Vec<_>>().join("+")),
        weapon(p.current).into(),
        b(p.keys.brass).into(),
        b(p.keys.iron).into(),
        n(p.cooldown),
        b(p.fire_held).into(),
        b(p.fire_pending).into(),
        nt(p.last_shot_tick),
        weapon(p.last_shot_weapon).into(),
        b(p.god).into(),
        b(p.moved).into(),
    ]
    .join(",");
    let s = &world.stats;
    let tiles: String = world.grid.tiles().iter().map(|t| tile_char(*t)).collect();
    [
        format!("tick={}", nt(world.tick)),
        format!("rng={}", ni(world.rng.state())),
        format!("status={}", status(world.status)),
        format!("player={player}"),
        format!("enemies={}", list(&world.enemies, enemy)),
        format!(
            "doors={}",
            list(&world.doors, |d| format!(
                "({},{},{},{},{},{})",
                ni(d.x),
                ni(d.y),
                lock(d.lock),
                n(d.open),
                door_state(d.state),
                n(d.timer)
            ))
        ),
        format!(
            "pushwalls={}",
            list(&world.pushwalls, |w| format!(
                "({},{},({},{}),{},{},{})",
                ni(w.x),
                ni(w.y),
                ni(w.dx),
                ni(w.dy),
                n(w.offset),
                b(w.active),
                b(w.done)
            ))
        ),
        format!(
            "pickups={}",
            list(&world.pickups, |k| format!("({},{},{},{})", pickup(k.kind), vec(k.pos), b(k.taken), opt(k.amount, ni)))
        ),
        format!("lights={}", list(&world.lights, |l| format!("({},{})", nu(l.id), b(l.broken)))),
        format!("alarm={},{},{}", b(world.alarm.active), nt(world.alarm.tick), b(world.alarm.locked)),
        format!("shots={}", list(&world.player_shots, |x| format!("({},{},{})", nt(x.tick), b(x.heard), n(x.weight)))),
        format!("stats={},{},{},{}", ni(s.kills), ni(s.enemies), ni(s.secrets), ni(s.secrets_total)),
        format!("grid={},{},{tiles}", ni(world.grid.width), ni(world.grid.height)),
        format!("events={}", list(events, event)),
    ]
    .join("|")
}

/// 32-bit FNV-1a over the (ASCII) string, as 8 hex digits.
pub fn fnv1a(s: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for byte in s.bytes() {
        h ^= u32::from(byte);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}
