'use strict';

const crypto = require('node:crypto');
const fs = require('node:fs');
const https = require('node:https');
const os = require('node:os');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

const PKG = require('../package.json');
const REPO = process.env.CANONTREE_REPO || 'RoTorEx/canontree';

function assetName() {
  const plat = process.platform;
  const arch = process.arch;
  if (plat === 'darwin' && arch === 'arm64') return 'canontree-macos-aarch64.tar.gz';
  if (plat === 'darwin' && arch === 'x64') return 'canontree-macos-x86_64.tar.gz';
  if (plat === 'linux' && arch === 'arm64') return 'canontree-linux-aarch64.tar.gz';
  if (plat === 'linux' && arch === 'x64') return 'canontree-linux-x86_64.tar.gz';
  throw new Error(`Unsupported platform ${plat}/${arch} for prebuilt canontree binary.`);
}

function cacheRoot() {
  if (process.env.CANONTREE_CACHE_DIR) return process.env.CANONTREE_CACHE_DIR;
  if (process.platform === 'darwin') {
    return path.join(os.homedir(), 'Library', 'Caches', 'canontree');
  }
  const xdg = process.env.XDG_CACHE_HOME || path.join(os.homedir(), '.cache');
  return path.join(xdg, 'canontree');
}

function fetchBuffer(url, redirects = 5) {
  return new Promise((resolve, reject) => {
    https.get(url, { headers: { 'User-Agent': `canontree-npm/${PKG.version}` } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        res.resume();
        if (redirects <= 0) return reject(new Error(`Too many redirects fetching ${url}`));
        return resolve(fetchBuffer(res.headers.location, redirects - 1));
      }
      if (res.statusCode !== 200) {
        res.resume();
        return reject(new Error(`HTTP ${res.statusCode} fetching ${url}`));
      }
      const chunks = [];
      res.on('data', (c) => chunks.push(c));
      res.on('end', () => resolve(Buffer.concat(chunks)));
    }).on('error', reject);
  });
}

async function ensureBinary() {
  const ver = PKG.version;
  const dir = path.join(cacheRoot(), `v${ver}`);
  const binPath = path.join(dir, 'canontree');
  if (fs.existsSync(binPath)) return binPath;

  const asset = assetName();
  const base = `https://github.com/${REPO}/releases/download/v${ver}`;
  const [tarBuf, sumsBuf] = await Promise.all([
    fetchBuffer(`${base}/${asset}`),
    fetchBuffer(`${base}/SHA256SUMS`),
  ]);

  const expectedLine = sumsBuf
    .toString('utf8')
    .split(/\r?\n/)
    .map((l) => l.trim().split(/\s+/))
    .find((parts) => parts.length >= 2 && parts[1].replace(/^\*/, '').endsWith(asset));
  if (!expectedLine) {
    throw new Error(`Missing SHA-256 entry for ${asset} in v${ver} SHA256SUMS`);
  }
  const actual = crypto.createHash('sha256').update(tarBuf).digest('hex');
  if (actual !== expectedLine[0].toLowerCase()) {
    throw new Error(`SHA-256 mismatch for ${asset}: expected ${expectedLine[0]}, got ${actual}`);
  }

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'canontree-npm-'));
  try {
    const tarPath = path.join(tmpDir, asset);
    fs.writeFileSync(tarPath, tarBuf);
    execFileSync('tar', ['-xzf', tarPath, '-C', tmpDir], { stdio: 'ignore' });
    fs.mkdirSync(dir, { recursive: true });
    const staged = path.join(dir, `.canontree.${process.pid}`);
    fs.copyFileSync(path.join(tmpDir, 'canontree'), staged);
    fs.chmodSync(staged, 0o755);
    fs.renameSync(staged, binPath);
    return binPath;
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

module.exports = { ensureBinary };
