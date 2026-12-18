// Package exactly the archives destined for GitHub. Run on the release host.
import { execFileSync } from 'node:child_process'
import { chmodSync, copyFileSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'

const version = process.env.VERSION
if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error('Expected VERSION=X.Y.Z')
const main = JSON.parse(readFileSync('npm/main/package.json', 'utf8'))
const out = resolve('dist/npm')
mkdirSync(out, { recursive: true })

function pack(key, manifest) {
  const cwd = `${out}/${key}`
  writeFileSync(`${cwd}/package.json`, JSON.stringify(manifest, null, 2) + '\n')
  copyFileSync('LICENSE', `${cwd}/LICENSE`)
  const file = execFileSync('npm', ['pack', '--silent', '--ignore-scripts'], { cwd, encoding: 'utf8' }).trim()
  renameSync(`${cwd}/${file}`, `${out}/${key}.tgz`)
}

for (const name of Object.keys(main.optionalDependencies)) {
  const key = name.slice(main.name.length + 1)
  const [os, cpu] = key.split('-')
  const win = os === 'win32'
  const archive = `dist/archives/tk_${win ? 'windows' : os}_${cpu === 'x64' ? 'amd64' : cpu}`
  const bin = `${out}/${key}/bin`
  mkdirSync(bin, { recursive: true })
  if (win) {
    execFileSync('unzip', ['-qo', `${archive}.zip`, 'tk.exe', '-d', bin])
  } else {
    execFileSync('tar', ['-xzf', `${archive}.tar.gz`, '-C', bin, './tk'])
    chmodSync(`${bin}/tk`, 0o755)
  }
  pack(key, { name, version, os: [os], cpu: [cpu], license: main.license,
    repository: main.repository, description: `tk binary for ${key}` })
  main.optionalDependencies[name] = version
}

mkdirSync(`${out}/main/bin`, { recursive: true })
copyFileSync('npm/main/bin/tk.js', `${out}/main/bin/tk.js`)
chmodSync(`${out}/main/bin/tk.js`, 0o755)
copyFileSync('README.md', `${out}/main/README.md`)
pack('main', { ...main, version })
