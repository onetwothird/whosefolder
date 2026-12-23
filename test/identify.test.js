import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { expand, groupOf, hasCommand, identify, KINDS, lookUp } from '../src/identify.js';

const catalog = JSON.parse(fs.readFileSync(new URL('../src/catalog.json', import.meta.url), 'utf8'));
const windows = process.platform === 'win32';

test('every catalog entry is complete', () => {
  for (const [name, entry] of Object.entries(catalog)) {
    assert.match(name, /^[._]/, name);
    assert.ok(entry.by && entry.holds, name);
    assert.ok(Object.hasOwn(KINDS, entry.kind), `${name}: ${entry.kind}`);
    assert.doesNotMatch(entry.holds, /\.$/, name);
    for (const key of Object.keys(entry)) assert.ok(['by', 'holds', 'kind', 'commands', 'paths'].includes(key), `${name}: ${key}`);
  }
});

test('anything that mentions keys, passwords or sign-ins is never called safe to delete', () => {
  for (const [name, entry] of Object.entries(catalog)) {
    if (/key|password|sign-in|token|certificate/i.test(entry.holds)) {
      assert.ok(!['cache', 'history'].includes(entry.kind), name);
    }
  }
});

test('matches exact names, patterns and other letter case', () => {
  assert.equal(lookUp('.cargo').by, 'Cargo (Rust)');
  assert.equal(lookUp('.zcompdump-host-5.9').by, 'Zsh');
  assert.equal(lookUp('.aider.chat.history.md').by, 'aider');
  assert.equal(lookUp('.aider-desk'), null);
  assert.equal(lookUp('.virtualbox').by, 'VirtualBox');
  assert.equal(lookUp('.constructor'), null);
  assert.equal(lookUp('constructor'), null);
});

test('finds commands on PATH without running them', (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'whosefolder-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  fs.writeFileSync(path.join(dir, windows ? 'cargo.exe' : 'cargo'), '');
  fs.writeFileSync(path.join(dir, windows ? 'sometool.cmd' : 'sometool'), '');
  const env = { [windows ? 'Path' : 'PATH']: dir };
  assert.equal(hasCommand('cargo', env), true);
  assert.equal(hasCommand('rustup', env), false);
  const context = { home: dir, env };
  assert.equal(identify('.cargo', context).installed, true);
  assert.equal(identify('.rustup', context).installed, false);
  assert.equal(identify('.gradle', context).installed, null);
  const guess = identify('.sometool', context);
  assert.match(guess.by, /going by the name/);
  assert.equal(groupOf(guess), 'unknown');
  assert.equal(identify('.never-heard-of-it', context).by, null);
});

test('keys are kept even when the program is gone', () => {
  const context = { home: '/none', env: { PATH: '' } };
  const group = (name) => groupOf(identify(name, context));
  assert.equal(group('.aws'), 'keep');
  assert.equal(group('.rustup'), 'leftover');
  assert.equal(group('.cache'), 'cache');
  assert.equal(group('.gradle'), 'used');
  assert.equal(group('.bash_history'), 'cache'); // Git for Windows brings Bash without adding it to PATH
});

test('an unset variable in a location never points somewhere else', () => {
  assert.equal(expand('%NOT_SET%/Programs/x', '/home/me', {}), null);
  assert.equal(expand('~/x', '/home/me', {}), path.normalize('/home/me/x'));
});
