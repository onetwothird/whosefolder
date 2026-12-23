// Prints the results for people.
import { KINDS } from './identify.js';

export const GROUPS = {
  leftover: ['Possible leftovers', 'I could not find the program that made these. Check before you delete anything.'],
  cache: ['Usually safe to delete', 'Caches and histories. Close the program first.'],
  used: ['Settings and data', 'Keep these while you use the program.'],
  keep: ['Keep', 'These can hold keys, sign-ins or other things you cannot get back.'],
  unknown: ['Not recognized', 'Not in the list yet. Look inside before you decide.'],
};

/** Remove control characters so a file name cannot drive the terminal. */
export function clean(value) {
  return String(value).replace(/[\u0000-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069]/g, '?');
}

export function formatSize(bytes) {
  if (bytes < 1000) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB', 'TB'];
  let value = bytes;
  let unit = -1;
  do {
    value /= 1000;
    unit++;
  } while (value >= 999.5 && unit < units.length - 1);
  return `${value < 10 ? value.toFixed(1) : Math.round(value)} ${units[unit]}`;
}

export function formatAge(time, now = Date.now()) {
  if (time === null || time === undefined) return '-';
  const days = Math.floor((now - time) / 86400000);
  if (days < 1) return 'today';
  if (days < 60) return `${days} day${days === 1 ? '' : 's'}`;
  if (days < 730) return `${Math.round(days / 30.4)} months`;
  return `${Math.floor(days / 365)} years`;
}

const cut = (text, width) => (text.length > width ? `${text.slice(0, width - 3)}...` : text);
const bySize = (a, b) => (b.bytes ?? 0) - (a.bytes ?? 0) || a.name.localeCompare(b.name);
const total = (items) => items.reduce((sum, item) => sum + (item.bytes ?? 0), 0);
const sizeOf = (item) => (item.bytes === undefined ? '' : `${item.complete ? '' : '>'}${formatSize(item.bytes)}`);

export function listText(items, { home, color = false, only = null, now = Date.now() }) {
  const paint = (code, text) => (color ? `\u001b[${code}m${text}\u001b[0m` : text);
  const sized = items.some((item) => item.bytes !== undefined);
  const shown = only ? items.filter((item) => item.group === only) : items;
  const out = [
    paint(1, 'whosefolder') + paint(2, `  ${shown.length} hidden item${shown.length === 1 ? '' : 's'} in ${clean(home)}${sized ? `, ${formatSize(total(shown))}` : ''}`),
    '',
  ];
  const heading = { leftover: 33, cache: 32, used: 36, keep: 31, unknown: 35 };
  const width = Math.min(30, Math.max(4, ...shown.map((item) => item.name.length)));
  for (const [group, [title, hint]] of Object.entries(GROUPS)) {
    const members = shown.filter((item) => item.group === group).sort(bySize);
    if (!members.length) continue;
    out.push(paint(heading[group], title) + (sized ? paint(2, `  ${formatSize(total(members))}`) : ''), paint(2, hint));
    for (const item of members) {
      const columns = sized ? `${sizeOf(item).padStart(9)}  ${formatAge(item.changed, now).padEnd(10)}` : '  ';
      out.push(`${paint(2, columns)}${cut(clean(item.name), width).padEnd(width)}  ${item.by ?? paint(2, 'unknown')}`);
    }
    out.push('');
  }
  if (!shown.length) out.push('Nothing to show.', '');
  if (sized) out.push(paint(2, 'The second column is when something inside last changed.'));
  if (items.some((item) => item.complete === false)) {
    out.push(paint(2, '> means at least this size: some files could not be read, or time ran out.'));
  }
  const example = shown.length ? [...shown].sort(bySize)[0].name : '.cache';
  out.push(paint(2, `For details, run: whosefolder ${clean(example)}`), '');
  return out.join('\n');
}

export function detailText(item, { color = false, now = Date.now() } = {}) {
  const paint = (code, text) => (color ? `\u001b[${code}m${text}\u001b[0m` : text);
  const rows = [];
  if (item.by) rows.push(['Made by', item.by]);
  if (item.holds) rows.push(['Holds', item.holds]);
  if (item.installed !== null) rows.push(['Program', item.installed ? 'found on this computer' : 'not found on this computer']);
  if (item.bytes !== undefined) {
    rows.push(['Size', `${sizeOf(item)} in ${item.files} file${item.files === 1 ? '' : 's'}`]);
    rows.push(['Last change', item.changed === null ? 'no files inside' : `${new Date(item.changed).toISOString().slice(0, 10)} (${formatAge(item.changed, now)}${formatAge(item.changed, now) === 'today' ? '' : ' ago'})`]);
  }
  if (item.exists === false) rows.push(['Here', 'no, you do not have this one']);
  rows.push(['Advice', item.kind ? KINDS[item.kind] : 'I do not know this one. Look inside before you decide.']);
  return [paint(1, clean(item.name)), ...rows.map(([label, value]) => `  ${paint(2, label.padEnd(12))}${clean(value)}`), ''].join('\n');
}
