// Validate the candidate before bundling. Stage only reviewed source types.
import assert from 'node:assert/strict'
import { copyFileSync, globSync, lstatSync, mkdirSync, readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

const read = file => readFileSync(file, 'utf8')
const pkg = JSON.parse(read('package.json'))
const lock = JSON.parse(read('package-lock.json'))
const native = JSON.parse(read('src-tauri/tauri.conf.json'))
const rust = read('src-tauri/Cargo.toml').split('[build-dependencies]')[0]
const cargo = read('src-tauri/Cargo.lock').split('[[package]]').find(section =>
  section.includes('name = "forever-companion"'))
const version = pkg.version
assert.match(version, /^\d+\.\d+\.\d+$/)
for (const v of [lock.version, lock.packages[''].version, native.version,
  rust.match(/^version\s*=\s*"([^"]+)"/m)?.[1], cargo?.match(/^version = "([^"]+)"/m)?.[1]]) {
  assert.equal(v, version, 'Version mismatch across release manifests')
}
if (process.env.GITHUB_REF_TYPE === 'tag') assert.equal(process.env.GITHUB_REF_NAME, 'v' + version)
assert.equal(pkg.license, 'MIT')
assert.equal(lock.packages[''].license, 'MIT')
assert.match(rust, /^license\s*=\s*"MIT"/m)
const notices = ['LICENSE', 'CREDITS.md', 'THIRD_PARTY_NOTICES.txt']
for (const file of notices) {
  assert.equal(native.bundle.resources['../' + file], file)
  assert.ok(read(file).trim(), 'Empty ' + file)
}
for (const file of native.bundle.icon) assert.ok(lstatSync(join('src-tauri', file)).size)
const source = [
  ...notices, 'README.md', '.gitignore', 'docs/*.md', 'docs/specs/*.md',
  'package.json', 'package-lock.json', 'index.html', 'vite.config.ts', 'tsconfig.json',
  'playwright.config.ts', 'tests/*.spec.ts', 'src/*.{svelte,ts,css,svg}', 'src/components/*.{svelte,svg}',
  'packaging/notices.py', 'packaging/supplemental-notices.json', 'packaging/*.{md,desktop,mjs,sh,nsh}', 'packaging/aur/*/PKGBUILD.in',
  'src-tauri/{Cargo.toml,Cargo.lock,build.rs,tauri.conf.json}', 'src-tauri/src/*.rs',
  'src-tauri/icons/{icon.ico,icon.png}', 'src-tauri/capabilities/main.json',
]
for (const pattern of source) {
  const files = globSync(pattern)
  assert.ok(files.length, 'Missing release input ' + pattern)
  for (const file of files) {
    assert.ok(lstatSync(file).isFile(), 'Unexpected file type ' + file)
    if (process.argv[2]) {
      const target = join(process.argv[2], file)
      mkdirSync(dirname(target), { recursive: true })
      copyFileSync(file, target)
    }
  }
}
console.log('Verified Forever Companion ' + version)
