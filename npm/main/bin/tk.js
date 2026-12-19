#!/usr/bin/env node
'use strict'

const { spawnSync } = require('child_process')
const { join } = require('path')

const key = `${process.platform}-${process.arch}`
const bin = join(__dirname, key + (process.platform === 'win32' ? '.exe' : ''))
const result = spawnSync(bin, process.argv.slice(2), { stdio: 'inherit' })
if (result.error) {
  const message = result.error.code === 'ENOENT' ? `no bundled binary for ${key}` : result.error.message
  process.stderr.write(`tk: ${message}\n`)
}
process.exit(result.status ?? 1)
