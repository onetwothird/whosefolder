import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { main } from '../src/cli.js';
import { formatAge, formatSize } from '../src/report.js';
import { measure } from '../src/scan.js';

async function setup(t) {
  const home = await fs.mkdtemp(path.join(os.tmpdir(), 'whosefolder-home-'));
  t.after(() => fs.rm(home, { recursive: true, force: true }));
  const add = async (name, bytes = 10) => {
    const file = path.join(home, name);
    await fs.mkdir(path.dirname(file), { recursive: true });
    await fs.writeFile(file, 'x'.repeat(bytes));
  };
  const run = async (...argv) => {
    let out = '';
    let err = '';
    const code = await main(argv, {
      home,
      stdout: { write: (text) => { out += text; } },
      stderr: { write: (text) => { err += text; } },
    });
    return { code, out, err };
  };
  return { home, add, run };
}

test('lists hidden items with sizes and ignores everything else', async (t) => {
  const { add, run } = await setup(t);
  await add('.ssh/id_ed25519', 400);
  await add('.cache/a/b/c.bin', 3000);
  await add('.cache/d.bin', 2000);
  await add('.mystery-thing/x', 5);
  await add('Documents/secret.txt', 9999);
  const { code, out } = await run('--json');
  assert.equal(code, 0);
  const items = Object.fromEntries(JSON.parse(out).map((item) => [item.name, item]));
  assert.deepEqual(Object.keys(items).sort(), ['.cache', '.mystery-thing', '.ssh']);
  assert.deepEqual([items['.cache'].bytes, items['.cache'].files, items['.cache'].complete], [5000, 2, true]);
  assert.deepEqual([items['.cache'].group, items['.ssh'].group, items['.mystery-thing'].group], ['cache', 'keep', 'unknown']);
  const text = (await run()).out;
  assert.match(text, /5\.0 KB\s+today\s+\.cache\s+Many programs/);
  assert.match(text, /Not recognized/);
  const caches = (await run('--caches')).out;
  assert.match(caches, /1 hidden item in/);
  assert.doesNotMatch(caches, /\.ssh/);
});

test('links are not followed', async (t) => {
  const { home, add, run } = await setup(t);
  await add('big/file.bin', 50000);
  await add('.cache/small.bin', 100);
  await fs.symlink(path.join(home, 'big'), path.join(home, '.cache', 'link'), 'junction');
  await fs.symlink(home, path.join(home, '.loop'), 'junction');
  const items = JSON.parse((await run('--json')).out);
  assert.ok(items.find((item) => item.name === '.cache').bytes < 5000);
  assert.equal(items.find((item) => item.name === '.loop').type, 'link');
});

test('explains one item, here or not', async (t) => {
  const { add, run } = await setup(t);
  await add('.ssh/config', 10);
  const here = (await run('.ssh')).out;
  assert.match(here, /Size\s+10 B in 1 file/);
  assert.match(here, /Keep it/);
  assert.match((await run('.gradle')).out, /you do not have this one/);
  const unknown = await run('.not-a-real-thing');
  assert.equal(unknown.code, 1);
  assert.match(unknown.err, /I do not know/);
});

test('says when time ran out', async (t) => {
  const { add, run } = await setup(t);
  for (let i = 0; i < 50; i++) await add(`.cache/${i}/f`, 10);
  const { out } = await run('--seconds', '0.0001');
  assert.match(out, /> means at least this size/);
});

test('reports progress while it measures', async (t) => {
  const { home, add } = await setup(t);
  for (let i = 0; i < 1500; i++) await add(`.cache/${i}/f`, 1);
  const seen = [];
  t.mock.timers.enable({ apis: ['setInterval'] });
  const done = measure([{ path: path.join(home, '.cache') }], { onProgress: (files) => seen.push(files) });
  t.mock.timers.tick(200);
  const [item] = await done;
  t.mock.timers.tick(1000);
  assert.equal(item.files, 1500);
  assert.equal(seen.length, 1); // the timer stops when measuring is done
});

test('rejects bad options and does not change anything', async (t) => {
  const { home, add, run } = await setup(t);
  await add('.cache/x');
  const before = await fs.readdir(home, { recursive: true });
  for (const argv of [['--nope'], ['a', 'b'], ['--seconds', 'x'], ['--caches', '--leftovers']]) {
    assert.equal((await run(...argv)).code, 1, argv.join(' '));
  }
  await run();
  await run('--no-size');
  assert.deepEqual(await fs.readdir(home, { recursive: true }), before);
});

test('formats sizes and ages', () => {
  assert.deepEqual([0, 999, 1000, 1540000, 999600, 25e9].map(formatSize), ['0 B', '999 B', '1.0 KB', '1.5 MB', '1.0 MB', '25 GB']);
  const day = 86400000;
  assert.deepEqual([0, 1, 59, 90, 800].map((days) => formatAge(0, days * day)), ['today', '1 day', '59 days', '3 months', '2 years']);
  assert.equal(formatAge(null), '-');
});
