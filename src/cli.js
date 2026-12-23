import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { parseArgs } from 'node:util';
import { groupOf, identify } from './identify.js';
import { detailText, listText } from './report.js';
import { measure, scan } from './scan.js';

const HELP = `whosefolder: find out which program made each hidden folder in your home folder

  whosefolder                 List everything, grouped by what you can do with it
  whosefolder .gradle         Explain one item, even if you do not have it
  whosefolder --leftovers     Only items whose program was not found
  whosefolder --caches        Only items that are usually safe to delete

Options:
  --no-size          Skip measuring sizes (instant)
  --seconds <n>      Stop measuring after this long (default 60)
  --json             Print JSON
  --version          Print the version

whosefolder only reads names, sizes and dates. It never opens your files, never
deletes anything and never uses the network.
`;

export async function main(argv, { home = os.homedir(), stdout = process.stdout, stderr = process.stderr } = {}) {
  const fail = (message) => {
    stderr.write(`whosefolder: ${message}\n`);
    return 1;
  };
  let args;
  try {
    args = parseArgs({
      args: argv,
      allowPositionals: true,
      options: {
        help: { type: 'boolean', short: 'h' },
        version: { type: 'boolean', short: 'v' },
        json: { type: 'boolean' },
        leftovers: { type: 'boolean' },
        caches: { type: 'boolean' },
        'no-size': { type: 'boolean' },
        seconds: { type: 'string' },
      },
    });
  } catch (error) {
    return fail(`${error.message.split('. ')[0]}. Run "whosefolder --help".`);
  }
  const { values, positionals } = args;
  if (values.help) {
    stdout.write(HELP);
    return 0;
  }
  if (values.version) {
    stdout.write(JSON.parse(await fs.readFile(new URL('../package.json', import.meta.url), 'utf8')).version + '\n');
    return 0;
  }
  if (positionals.length > 1) return fail('give one name at a time.');
  if (values.leftovers && values.caches) return fail('use either --leftovers or --caches.');
  const seconds = Number(values.seconds ?? 60);
  if (!(seconds > 0)) return fail('--seconds needs a number above 0.');
  const color = Boolean(stdout.isTTY) && !process.env.NO_COLOR;

  try {
    if (positionals.length) {
      const name = path.basename(positionals[0]);
      const file = path.join(home, name);
      const exists = Boolean(await fs.lstat(file).catch(() => null));
      const item = { name, path: file, ...identify(name, { home }), exists };
      item.group = groupOf(item);
      if (!exists && !item.by) return fail(`I do not know "${name}", and it is not in your home folder.`);
      if (exists && !values['no-size']) await measure([item], { deadline: Date.now() + seconds * 1000 });
      stdout.write(values.json ? JSON.stringify(item, null, 2) + '\n' : detailText(item, { color }));
      return 0;
    }
    const live = Boolean(stderr.isTTY) && !values['no-size'];
    const onProgress = live ? (files) => stderr.write(`\rMeasuring: ${files.toLocaleString('en')} files`) : undefined;
    const items = await scan({ home, sizes: !values['no-size'], seconds, onProgress });
    if (live) stderr.write(`\r${' '.repeat(40)}\r`);
    const only = values.leftovers ? 'leftover' : values.caches ? 'cache' : null;
    if (values.json) {
      stdout.write(JSON.stringify(only ? items.filter((item) => item.group === only) : items, null, 2) + '\n');
    } else stdout.write(listText(items, { home, color, only }));
    return 0;
  } catch (error) {
    return fail(error.message);
  }
}
