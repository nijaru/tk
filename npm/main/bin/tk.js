#!/usr/bin/env node
'use strict'

const { spawnSync } = require('child_process')

const key = `${process.platform}-${process.arch}`
const pkg = `@nijaru/tk-${key}`
if (!(pkg in require('../package.json').optionalDependencies)) {
  process.stderr.write(`tk: unsupported platform ${key}\n`)
  process.exit(1)
}
const bin = `${pkg}/bin/${process.platform === 'win32' ? 'tk.exe' : 'tk'}`

let resolved
try {
  resolved = require.resolve(bin)
} catch {
  process.stderr.write(`tk: binary not found — try reinstalling: npm install -g @nijaru/tk\n`)
  process.exit(1)
}

const result = spawnSync(resolved, process.argv.slice(2), { stdio: 'inherit' })
if (result.error) process.stderr.write(`tk: ${result.error.message}\n`)
process.exit(result.status ?? 1)
