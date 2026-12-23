// Lists hidden items in the home folder and measures them. Reads names, sizes and dates only.
import fs from 'node:fs/promises';
import path from 'node:path';
import { groupOf, identify } from './identify.js';

const WORKERS = 32;

/** Run jobs with a fixed number at a time. A job may add more jobs to the queue. */
async function drain(queue, work) {
  let active = 0;
  await new Promise((resolve, reject) => {
    const next = () => {
      if (!queue.length && !active) return resolve();
      while (active < WORKERS && queue.length) {
        active++;
        work(queue.pop()).then(() => { active--; next(); }, reject);
      }
    };
    next();
  });
}

export async function measure(items, { deadline = Infinity, onProgress } = {}) {
  const queue = [];
  for (const item of items) {
    Object.assign(item, { bytes: 0, files: 0, changed: null, complete: true });
    queue.push({ item, file: item.path });
  }
  const note = (item, stat) => {
    item.bytes += stat.size;
    item.files += 1;
    if (item.changed === null || stat.mtimeMs > item.changed) item.changed = stat.mtimeMs;
  };
  const timer = onProgress && setInterval(() => onProgress(items.reduce((sum, item) => sum + item.files, 0)), 200);
  const work = async ({ item, file, isFolder }) => {
    if (Date.now() > deadline) {
      item.complete = false;
      return;
    }
    try {
      if (!isFolder) {
        const stat = await fs.lstat(file);
        if (stat.isDirectory()) queue.push({ item, file, isFolder: true });
        else note(item, stat); // links are counted as links and never followed
        return;
      }
      const entries = await fs.readdir(file, { withFileTypes: true });
      const files = [];
      for (const entry of entries) {
        const full = path.join(file, entry.name);
        if (entry.isDirectory()) queue.push({ item, file: full, isFolder: true });
        else files.push(full);
      }
      for (let start = 0; start < files.length; start += 64) {
        const stats = await Promise.all(files.slice(start, start + 64).map((name) => fs.lstat(name).catch(() => null)));
        for (const stat of stats) {
          if (stat) note(item, stat);
          else item.complete = false;
        }
      }
    } catch {
      item.complete = false; // no permission, or it was removed while we looked
    }
  };
  try {
    await drain(queue, work);
  } finally {
    clearInterval(timer);
  }
  return items;
}

export async function scan({ home, env = process.env, platform = process.platform, sizes = true, seconds = 60, onProgress }) {
  const entries = await fs.readdir(home, { withFileTypes: true });
  const items = entries
    .filter((entry) => /^\.[^.]/.test(entry.name) || /^_(netrc|vimrc|viminfo)$/.test(entry.name))
    .map((entry) => {
      const item = {
        name: entry.name,
        path: path.join(home, entry.name),
        type: entry.isSymbolicLink() ? 'link' : entry.isDirectory() ? 'folder' : 'file',
        ...identify(entry.name, { home, env, platform }),
      };
      return { ...item, group: groupOf(item) };
    });
  if (sizes) await measure(items, { deadline: Date.now() + seconds * 1000, onProgress });
  return items;
}
