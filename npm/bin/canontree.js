#!/usr/bin/env node
'use strict';

const { spawn } = require('node:child_process');
const { ensureBinary } = require('../lib/ensure-binary');

(async () => {
  try {
    const bin = await ensureBinary();
    const child = spawn(bin, process.argv.slice(2), { stdio: 'inherit' });
    child.on('exit', (code, signal) => {
      if (signal) process.kill(process.pid, signal);
      process.exit(code ?? 1);
    });
  } catch (err) {
    process.stderr.write(`canontree: ${err.message}\n`);
    process.exit(1);
  }
})();
