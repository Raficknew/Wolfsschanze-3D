import { describe, expect, it } from 'vitest';
import { createRng } from '../../src/core/rng';
import { GIVE_ALL_LOADOUT } from '../../src/dev/loadout';
import { BOSS_ARENA_LEVEL, LEVEL_1, TEST_LEVEL } from '../../src/level/levels';
import { parseLevel } from '../../src/level/parse';
import type { LevelSource } from '../../src/level/types';
import { squads } from '../../src/sim/ai/tactics';
import { hashWorld } from '../../src/sim/hash';
import type { Command, Loadout, OrderId, SquadAdvice, World } from '../../src/sim/types';
import { DEFAULT_LOADOUT, createWorld, step, takeEvents } from '../../src/sim/world';
import { GOLDEN_HASH, runVanilla } from '../sim/vanillaRun';
import { canonical, fnv1a } from './fingerprint';
import { env, nodeFs } from './node';

/**
 * Oracle fixtures for the Rust port (crates/wolfs-sim/tests/oracle.rs): each scenario is run in this TypeScript sim and
 * written as its commands plus the fingerprint (tests/port/fingerprint.ts) of the world after every tick.
 *
 *   WRITE_ORACLE=1 npx vitest run tests/port/exportOracle.test.ts       rewrite crates/wolfs-sim/tests/oracle/*.json
 *   ORACLE_DUMP=<scenario>:<tick> npx vitest run tests/port/exportOracle.test.ts
 *       print the canonical string after <tick> steps (0 = the fresh world) and write it to
 *       /tmp/oracle-ts-<scenario>-<tick>.txt, to diff against the Rust test's /tmp/oracle-rust-<scenario>-<tick>.txt.
 *   CHECK_ORACLE=1 npx vitest run tests/port/exportOracle.test.ts       check that every fixture is up to date
 *
 * Without any of these variables the suite is skipped (it runs every scenario, which takes a while).
 */

const OUT = new URL('../../crates/wolfs-sim/tests/oracle/', import.meta.url);

type LevelId = 'level1' | 'test' | 'bossArena';
const LEVELS: Readonly<Record<LevelId, LevelSource>> = { level1: LEVEL_1, test: TEST_LEVEL, bossArena: BOSS_ARENA_LEVEL };

interface Scenario {
  name: string;
  level: LevelId;
  seed: number;
  loadout: Loadout;
  god: boolean;
  ticks: number;
  /** The command for step `i` (the world is the one about to be stepped). */
  command: (world: World, i: number) => Command;
  /** Stop this many ticks after the player died (the sim no longer changes then). */
  stopAfterDeath?: number;
}

/**
 * The command script of tests/sim/vanillaRun.ts, generalised over its seed and opening length: an opening that walks
 * east, firing and using, then a seeded random mix. With (20261203, 900 / 300) it is exactly that script (checked
 * below against GOLDEN_HASH).
 */
function script(cmdSeed: number, opening: number): (i: number) => Command {
  const r = createRng(cmdSeed);
  const cache: Command[] = [];
  const make = (i: number): Command => {
    if (i < opening) {
      return { forward: i % 40 < 30 ? 1 : 0, strafe: 0, turn: 0, fire: true, firePressed: i % 8 === 0, use: i % 20 === 0 };
    }
    const pick = (): -1 | 0 | 1 => (Math.floor(r.next() * 3) - 1) as -1 | 0 | 1;
    const fire = r.next() < 0.3;
    return { forward: pick(), strafe: pick(), turn: (r.next() - 0.5) * 0.2, fire, firePressed: fire && r.next() < 0.5, use: r.next() < 0.1 };
  };
  return (i) => {
    while (cache.length <= i) cache.push(make(cache.length));
    return cache[i]!;
  };
}

const VANILLA_SEED = 7;
const CMD_SEED = 20261203;
const opening = (level: LevelId): number => (level === 'level1' ? 900 : 300);
const vanilla = (level: LevelId) => {
  const s = script(CMD_SEED, opening(level));
  return (_w: World, i: number): Command => s(i);
};

/** Advice of tests/sim/ai/tactics.test.ts ('same seed and same advice stream'): every 90 ticks, every squad. */
const adviseLevel1 = (world: World, tick: number): SquadAdvice[] | undefined =>
  tick % 90 !== 0
    ? undefined
    : squads(world).map((squad, k) => ({
        squad,
        order: { hold: 1, push: 2 + k, flank: 1, ambush: 1, fallBack: 1, raiseAlarm: 1 },
        aggression: [1, 2, 1] as [number, number, number],
      }));

/** Advice of tests/tactics/log.test.ts: at tick 30 of every 60, every squad. */
const adviseTest = (world: World, tick: number): SquadAdvice[] | undefined =>
  tick % 60 === 30
    ? squads(world).map((squad) => ({ squad, order: { push: 0.5, flank: 0.3, hold: 0.2 }, aggression: [0.2, 0.5, 0.3] }))
    : undefined;

const withAdvice =
  (level: LevelId, advise: (w: World, tick: number) => SquadAdvice[] | undefined) =>
  (w: World, i: number): Command => {
    const cmd = vanilla(level)(w, i);
    return { ...cmd, tactics: advise(w, i) };
  };

/** Walks into the boss arena with the heavy machine gun: opens the door, then fires while weaving towards him. */
function bossScript(): (w: World, i: number) => Command {
  const r = createRng(5150);
  const cache: Command[] = [];
  const make = (i: number): Command => {
    if (i < 90) return { forward: 1, strafe: 0, turn: 0, fire: false, use: i % 10 === 0, select: i === 0 ? 'hmg' : undefined };
    const strafe = (Math.floor(r.next() * 3) - 1) as -1 | 0 | 1;
    const forward = r.next() < 0.7 ? 1 : 0;
    const turn = (r.next() - 0.5) * 0.06;
    return { forward, strafe, turn, fire: r.next() < 0.8, use: false };
  };
  return (_w, i) => {
    while (cache.length <= i) cache.push(make(cache.length));
    return cache[i]!;
  };
}

/**
 * Walks east through the cellar and the knife corridor into the guard room without ever attacking, opening doors and
 * turning a little now and then, so the guards there shoot the player dead.
 */
function deathScript(): (w: World, i: number) => Command {
  const r = createRng(424242);
  const cache: Command[] = [];
  const make = (i: number): Command => {
    const turn = i > 600 && r.next() < 0.05 ? (r.next() - 0.5) * 0.4 : 0;
    return { forward: 1, strafe: 0, turn, fire: false, use: i % 20 === 0 };
  };
  return (_w, i) => {
    while (cache.length <= i) cache.push(make(cache.length));
    return cache[i]!;
  };
}

/** A vanilla-style script with weapon switching: a select every 250 ticks and a wheel step every 170. */
function switchingScript(cmdSeed: number, open: number): (w: World, i: number) => Command {
  const s = script(cmdSeed, open);
  const order = ['hmg', 'knife', 'lmg', 'pistol'] as const;
  return (_w, i) => {
    const cmd: Command = { ...s(i) };
    if (i % 250 === 125) cmd.select = order[(i / 250) % 4 | 0];
    if (i % 170 === 85) cmd.cycle = i % 340 === 85 ? 1 : -1;
    return cmd;
  };
}

const SCENARIOS: Scenario[] = [
  { name: 'vanilla-level1', level: 'level1', seed: VANILLA_SEED, loadout: DEFAULT_LOADOUT, god: true, ticks: 3600, command: vanilla('level1') },
  { name: 'vanilla-test', level: 'test', seed: VANILLA_SEED, loadout: DEFAULT_LOADOUT, god: true, ticks: 3600, command: vanilla('test') },
  { name: 'tactics-level1', level: 'level1', seed: VANILLA_SEED, loadout: DEFAULT_LOADOUT, god: true, ticks: 3600, command: withAdvice('level1', adviseLevel1) },
  { name: 'tactics-test', level: 'test', seed: VANILLA_SEED, loadout: DEFAULT_LOADOUT, god: true, ticks: 3600, command: withAdvice('test', adviseTest) },
  { name: 'boss-arena', level: 'bossArena', seed: 11, loadout: GIVE_ALL_LOADOUT, god: true, ticks: 2400, command: bossScript() },
  {
    name: 'death-level1',
    level: 'level1',
    seed: 3,
    loadout: DEFAULT_LOADOUT,
    god: false,
    ticks: 7200,
    command: deathScript(),
    stopAfterDeath: 30,
  },
  {
    name: 'seed-level1-1234',
    level: 'level1',
    seed: 1234,
    loadout: DEFAULT_LOADOUT,
    god: true,
    ticks: 2400,
    command: (() => {
      const s = script(99, 900);
      return (_w: World, i: number) => s(i);
    })(),
  },
  {
    name: 'seed-test-99',
    level: 'test',
    seed: 99,
    loadout: DEFAULT_LOADOUT,
    god: true,
    ticks: 2400,
    command: (() => {
      const s = script(7, 300);
      return (_w: World, i: number) => s(i);
    })(),
  },
  { name: 'switching-level1-42', level: 'level1', seed: 42, loadout: GIVE_ALL_LOADOUT, god: true, ticks: 2400, command: switchingScript(2026, 600) },
];

// ---- Encoding ---------------------------------------------------------------------------------------------------

/** A command as `forward,strafe,turn,flags[,select,cycle]`; flags: 1 fire, 2 firePressed, 4 use. */
function encodeCommand(c: Command): string {
  const flags = (c.fire ? 1 : 0) | (c.firePressed === true ? 2 : 0) | (c.use ? 4 : 0);
  let s = `${c.forward},${c.strafe},${String(c.turn)},${flags}`;
  if (c.select !== undefined || c.cycle !== undefined) s += `,${c.select ?? ''},${c.cycle ?? ''}`;
  return s;
}

const ORDER_IDS: readonly OrderId[] = ['hold', 'push', 'flank', 'ambush', 'fallBack', 'raiseAlarm'];

/** Advice as `squad;w_hold;...;w_raiseAlarm;a0;a1;a2` (a missing order weight is 0; `~` for an invalid aggression). */
function encodeAdvice(a: SquadAdvice): string {
  const weights = ORDER_IDS.map((id) => {
    const v = a.order[id];
    return typeof v === 'number' ? String(v) : '0';
  });
  const aggr = Array.isArray(a.aggression) && a.aggression.length === 3 ? a.aggression.map(String) : ['~'];
  return [String(a.squad), ...weights, ...aggr].join(';');
}

/** Run-length encoding: a repeated command becomes `cmd@count`. */
function rle(cmds: string[]): string[] {
  const out: string[] = [];
  for (let i = 0; i < cmds.length; ) {
    let j = i + 1;
    while (j < cmds.length && cmds[j] === cmds[i]) j++;
    out.push(j - i > 1 ? `${cmds[i]}@${j - i}` : cmds[i]!);
    i = j;
  }
  return out;
}

interface Run {
  world: World;
  text: string;
  /** Canonical string after each step, kept only for the dump. */
  canonicals?: string[];
}

function run(sc: Scenario, keepCanonical = false): Run {
  const world = createWorld(parseLevel(LEVELS[sc.level]), sc.seed, sc.loadout);
  world.player.god = sc.god;
  const initialCanon = canonical(world, []);
  const canonicals = keepCanonical ? [initialCanon] : undefined;
  const commands: string[] = [];
  const advice: Record<string, string[]> = {};
  let prints = '';
  let deadAt = -1;
  for (let i = 0; i < sc.ticks; i++) {
    const cmd = sc.command(world, i);
    commands.push(encodeCommand(cmd));
    if (cmd.tactics && cmd.tactics.length > 0) advice[String(i)] = cmd.tactics.map(encodeAdvice);
    step(world, cmd);
    const events = takeEvents(world);
    const canon = canonical(world, events);
    canonicals?.push(canon);
    prints += fnv1a(canon);
    if (world.status === 'dead' && deadAt < 0) deadAt = i;
    if (sc.stopAfterDeath !== undefined && deadAt >= 0 && i - deadAt >= sc.stopAfterDeath) break;
  }
  const file = {
    name: sc.name,
    level: sc.level,
    seed: sc.seed,
    loadout: sc.loadout,
    god: sc.god,
    commands: rle(commands),
    advice,
    initial: fnv1a(initialCanon),
    fingerprints: prints,
    final: { tick: world.tick, status: world.status, kills: world.stats.kills, alarm: world.alarm.active },
  };
  return { world, text: `${JSON.stringify(file)}\n`, canonicals };
}

// ---- Tests ------------------------------------------------------------------------------------------------------

/** Slow (every scenario runs), so it runs only on request: WRITE_ORACLE, ORACLE_DUMP or CHECK_ORACLE=1. */
const ON = env.WRITE_ORACLE === '1' || env.ORACLE_DUMP !== undefined || env.CHECK_ORACLE === '1';

describe.skipIf(!ON)('Rust oracle fixtures', () => {
  it('the scripts reproduce the vanilla runs they are based on', () => {
    expect(hashWorld(run(SCENARIOS[0]!).world)).toBe(GOLDEN_HASH.level1);
    expect(hashWorld(run(SCENARIOS[1]!).world)).toBe(GOLDEN_HASH.test);
    expect(hashWorld(run(SCENARIOS[2]!).world)).toBe(hashWorld(runVanilla('level1', { tactics: adviseLevel1 }).world));
    expect(hashWorld(run(SCENARIOS[3]!).world)).toBe(hashWorld(runVanilla('test', { tactics: adviseTest }).world));
  });

  it('every scenario does what it is there for', () => {
    const byName = (name: string): World => run(SCENARIOS.find((s) => s.name === name)!).world;
    expect(byName('death-level1').status).toBe('dead');
    const boss = byName('boss-arena');
    expect(boss.enemies.find((e) => e.kind === 'boss')?.boss?.active).toBe(true);
    expect(boss.enemies.some((e) => e.owner !== undefined)).toBe(true);
  });

  for (const sc of SCENARIOS) {
    it(`${sc.name}.json is up to date`, async () => {
      const fs = await nodeFs();
      const file = new URL(`${sc.name}.json`, OUT);
      const dump = env.ORACLE_DUMP;
      const wantDump = dump !== undefined && dump.split(':')[0] === sc.name;
      const r = run(sc, wantDump);
      if (wantDump) {
        const tick = Number(dump.split(':')[1] ?? '0');
        const text = r.canonicals![tick] ?? `(no tick ${tick})`;
        console.log(`ORACLE_DUMP ${sc.name} after ${tick} steps:\n${text}`);
        fs.writeFileSync(new URL(`file:///tmp/oracle-ts-${sc.name}-${tick}.txt`), `${text}\n`);
      }
      if (env.WRITE_ORACLE === '1') {
        fs.mkdirSync(OUT, { recursive: true });
        fs.writeFileSync(file, r.text);
      }
      expect(fs.existsSync(file), `${sc.name}.json is missing: run with WRITE_ORACLE=1`).toBe(true);
      expect(fs.readFileSync(file, 'utf8') === r.text, `${sc.name}.json is stale: run with WRITE_ORACLE=1`).toBe(true);
    });
  }
});
