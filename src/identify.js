// Works out which program made an item, and whether that program is still here.
import fs from 'node:fs';
import path from 'node:path';

const catalog = JSON.parse(fs.readFileSync(new URL('./catalog.json', import.meta.url), 'utf8'));
const patterns = Object.keys(catalog).filter((name) => name.endsWith('*'));

export const KINDS = {
  secret: 'Keep it. It can hold keys, sign-ins or other things you cannot get back.',
  data: 'Look inside first. It can hold things you made, installed or set up.',
  settings: 'Keep it if you still use the program.',
  cache: 'Usually safe to delete while the program is closed. It is made again when needed.',
  history: 'Safe to delete if you do not need your past commands or searches.',
};

export function lookUp(name) {
  if (Object.hasOwn(catalog, name)) return catalog[name];
  const pattern = patterns.find((entry) => name.startsWith(entry.slice(0, -1)));
  if (pattern) return catalog[pattern];
  // Windows and macOS usually ignore letter case in names.
  const other = Object.keys(catalog).find((entry) => entry.toLowerCase() === name.toLowerCase());
  return other ? catalog[other] : null;
}

const isFile = (file) => fs.statSync(file, { throwIfNoEntry: false })?.isFile() ?? false;

/** Look for a command on PATH without running it. */
export function hasCommand(command, env = process.env, platform = process.platform) {
  const key = Object.keys(env).find((name) => name.toLowerCase() === 'path');
  const windows = platform === 'win32';
  const endings = windows ? (env.PATHEXT || '.COM;.EXE;.BAT;.CMD').split(';').filter(Boolean) : [''];
  return (env[key] ?? '').split(windows ? ';' : ':').some((dir) => {
    const folder = dir.replace(/^"|"$/g, '');
    if (!folder) return false;
    try {
      return endings.some((ending) => isFile(path.join(folder, command + ending)));
    } catch {
      return false; // a folder we may not read
    }
  });
}

export function expand(location, home, env = process.env) {
  let known = true;
  const full = location.replace(/^~/, () => home).replace(/%(\w+)%/g, (_, name) => {
    const value = env[Object.keys(env).find((key) => key.toLowerCase() === name.toLowerCase())];
    if (!value) known = false;
    return value ?? '';
  });
  return known ? path.normalize(full) : null;
}

/** true: found, false: not found, null: there is no reliable way to tell. */
export function isInstalled(entry, { home, env = process.env, platform = process.platform }) {
  const places = entry.paths?.[platform] ?? [];
  if (!entry.commands?.length && !places.length) return null;
  if (entry.commands?.some((command) => hasCommand(command, env, platform))) return true;
  return places.some((place) => {
    const full = expand(place, home, env);
    return full !== null && fs.existsSync(full);
  });
}

export function identify(name, context) {
  const entry = lookUp(name);
  if (entry) {
    return { by: entry.by, holds: entry.holds, kind: entry.kind, installed: isInstalled(entry, context), known: true };
  }
  const command = name.replace(/^[._]/, '').replace(/(rc|_history|\.json|\.toml|\.ya?ml)$/i, '');
  if (/^[A-Za-z][\w-]+$/.test(command) && hasCommand(command, context.env, context.platform)) {
    return { by: `${command}, going by the name`, holds: null, kind: null, installed: true, known: false };
  }
  return { by: null, holds: null, kind: null, installed: null, known: false };
}

/** Each item goes in one group. Anything that can hold keys is never called a leftover. */
export function groupOf(item) {
  if (item.kind === 'secret') return 'keep';
  if (item.known && item.installed === false) return 'leftover';
  if (item.kind === 'cache' || item.kind === 'history') return 'cache';
  if (item.known) return 'used';
  return 'unknown';
}
