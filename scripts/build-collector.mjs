// Builds netra-collector (release) and places it where Tauri's `externalBin`
// expects it: src-tauri/binaries/netra-collector-<target-triple>.exe.
// The installer then puts it next to netra-desktop.exe as netra-collector.exe.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const srcTauri = join(root, 'src-tauri')
const triple = execFileSync('rustc', ['-vV'], { encoding: 'utf8' }).match(/host: (\S+)/)?.[1]
if (!triple) throw new Error('could not determine the Rust target triple')
execFileSync('cargo', ['build', '--release', '-p', 'netra-collector'], { cwd: srcTauri, stdio: 'inherit' })
// Cargo may use a shared target directory (see .cargo/config.toml), so ask it where the output is.
const meta = JSON.parse(
  execFileSync('cargo', ['metadata', '--no-deps', '--format-version', '1'], { cwd: srcTauri, encoding: 'utf8' }),
)
const out = join(srcTauri, 'binaries')
mkdirSync(out, { recursive: true })
copyFileSync(join(meta.target_directory, 'release', 'netra-collector.exe'), join(out, `netra-collector-${triple}.exe`))
console.log(`collector staged for ${triple}`)
