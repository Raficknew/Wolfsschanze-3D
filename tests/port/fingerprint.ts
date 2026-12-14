import type { Vec2 } from '../../src/core/math';
import type { Tile } from '../../src/level/types';
import type { ActiveOrder, Enemy, SimEvent, World } from '../../src/sim/types';

/**
 * Canonical per-tick fingerprint of a world for the Rust port's oracle test. The Rust twin is
 * crates/wolfs-sim/tests/oracle_support/fingerprint.rs: both must build exactly the same string, field for field.
 *
 * Format: sections `name=...` joined by `|`; fields joined by `,`; list items joined by `;` inside `[...]`; nested
 * values inside `(...)`. Every number is the 16 lowercase hex digits of its IEEE-754 bits (so equality is exact,
 * -0 differs from 0), booleans are `T`/`F`, a missing optional is `~`, enums are their TypeScript names.
 */

const view = new DataView(new ArrayBuffer(8));

/** The 16 hex digits of a number's f64 bits. */
export function n(v: number): string {
  view.setFloat64(0, v);
  return view.getUint32(0).toString(16).padStart(8, '0') + view.getUint32(4).toString(16).padStart(8, '0');
}

const b = (v: boolean): string => (v ? 'T' : 'F');
const opt = <T>(v: T | undefined, f: (x: T) => string): string => (v === undefined ? '~' : f(v));
const vec = (p: Vec2): string => `(${n(p.x)},${n(p.y)})`;
const list = <T>(xs: readonly T[], f: (x: T) => string): string => `[${xs.map(f).join(';')}]`;

const TILE_CHAR: Readonly<Record<Tile, string>> = {
  empty: '.',
  wall: '#',
  door: 'D',
  brassDoor: 'B',
  ironDoor: 'I',
  pushwall: 'P',
  elevator: 'E',
  alarmSwitch: 'A',
};

function order(o: ActiveOrder): string {
  return `(${o.kind},${n(o.aggression)},${opt(o.target, vec)},${opt(o.face, vec)},${n(o.until)})`;
}

function enemy(e: Enemy): string {
  const boss = (s: NonNullable<Enemy['boss']>): string =>
    `(${n(s.arena.x0)},${n(s.arena.y0)},${n(s.arena.x1)},${n(s.arena.y1)},${b(s.active)},${n(s.activeTick)},${n(s.dogsOwed)},${n(s.dogsReleased)})`;
  return [
    n(e.id),
    e.kind,
    vec(e.pos),
    n(e.angle),
    n(e.health),
    e.state,
    n(e.stateTime),
    list(e.patrol, vec),
    n(e.patrolIdx),
    n(e.patrolDir),
    list(e.path, vec),
    opt(e.lastSeen, vec),
    n(e.reaction),
    n(e.cooldown),
    n(e.shots),
    opt(e.partner, n),
    opt(e.bossId, (s) => s),
    n(e.repath),
    n(e.blocked),
    opt(e.blockedBy, n),
    n(e.giveWay),
    n(e.stall),
    n(e.walk),
    b(e.moved),
    n(e.lastShotTick),
    n(e.deathTick),
    opt(e.runTo, vec),
    opt(e.wander, vec),
    n(e.pause),
    `(${vec(e.home.pos)},${n(e.home.angle)},${list(e.home.patrol, vec)})`,
    b(e.returnHome),
    n(e.yields),
    opt(e.owner, n),
    opt(e.boss, boss),
    opt(e.order, order),
  ].join(',');
}

function event(ev: SimEvent): string {
  switch (ev.t) {
    case 'shot':
      return `shot(${ev.by === 'player' ? 'player' : n(ev.by)},${ev.weapon},${vec(ev.pos)})`;
    case 'hit':
      return `hit(${ev.target === 'player' ? 'player' : n(ev.target)},${n(ev.dmg)})`;
    case 'door':
      return `door(${n(ev.x)},${n(ev.y)},${b(ev.open)})`;
    case 'locked':
      return `locked(${ev.key})`;
    case 'pushwall':
      return `pushwall(${n(ev.x)},${n(ev.y)})`;
    case 'pickup':
      return `pickup(${ev.kind})`;
    case 'alert':
    case 'death':
    case 'bark':
      return `${ev.t}(${n(ev.enemy)})`;
    case 'lampBroken':
      return `lampBroken(${n(ev.light)})`;
    case 'orderChosen':
      return `orderChosen(${n(ev.squad)},${ev.order})`;
    default:
      return ev.t;
  }
}

/** The canonical string of `world` after a tick whose drained events are `events`. */
export function canonical(world: World, events: readonly SimEvent[]): string {
  const p = world.player;
  const player = [
    vec(p.pos),
    n(p.angle),
    n(p.health),
    n(p.ammo),
    `(${p.weapons.join('+')})`,
    p.current,
    b(p.keys.brass),
    b(p.keys.iron),
    n(p.cooldown),
    b(p.fireHeld),
    b(p.firePending),
    n(p.lastShotTick),
    p.lastShotWeapon,
    b(p.god),
    b(p.moved),
  ].join(',');
  const s = world.stats;
  return [
    `tick=${n(world.tick)}`,
    `rng=${n(world.rng.getState())}`,
    `status=${world.status}`,
    `player=${player}`,
    `enemies=${list(world.enemies, enemy)}`,
    `doors=${list(world.doors, (d) => `(${n(d.x)},${n(d.y)},${d.lock},${n(d.open)},${d.state},${n(d.timer)})`)}`,
    `pushwalls=${list(world.pushwalls, (w) => `(${n(w.x)},${n(w.y)},${vec(w.dir)},${n(w.offset)},${b(w.active)},${b(w.done)})`)}`,
    `pickups=${list(world.pickups, (k) => `(${k.kind},${vec(k.pos)},${b(k.taken)},${opt(k.amount, n)})`)}`,
    `lights=${list(world.lights, (l) => `(${n(l.id)},${b(l.broken)})`)}`,
    `alarm=${b(world.alarm.active)},${n(world.alarm.tick)},${b(world.alarm.locked === true)}`,
    `shots=${list(world.playerShots, (x) => `(${n(x.tick)},${b(x.heard)},${n(x.weight ?? 1)})`)}`,
    `stats=${n(s.kills)},${n(s.enemies)},${n(s.secrets)},${n(s.secretsTotal)}`,
    `grid=${n(world.grid.width)},${n(world.grid.height)},${world.grid.getTiles().map((t) => TILE_CHAR[t]).join('')}`,
    `events=${list(events, event)}`,
  ].join('|');
}

/** 32-bit FNV-1a over the string's UTF-16 code units (the string is ASCII), as 8 hex digits. */
export function fnv1a(s: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(16).padStart(8, '0');
}

export const fingerprint = (world: World, events: readonly SimEvent[]): string => fnv1a(canonical(world, events));
