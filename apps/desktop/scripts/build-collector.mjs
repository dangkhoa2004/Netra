// Builds netra-collector (release) and places it where Tauri's `externalBin`
// expects it: src-tauri/binaries/netra-collector-<target-triple>.exe.
// The installer then puts it next to netra-desktop.exe as netra-collector.exe.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..', '..', '..')
const triple = execFileSync('rustc', ['-vV'], { encoding: 'utf8' }).match(/host: (\S+)/)?.[1]
if (!triple) throw new Error('could not determine the Rust target triple')
execFileSync('cargo', ['build', '--release', '-p', 'netra-collector'], { cwd: root, stdio: 'inherit' })
const out = join(root, 'apps', 'desktop', 'src-tauri', 'binaries')
mkdirSync(out, { recursive: true })
copyFileSync(join(root, 'target', 'release', 'netra-collector.exe'), join(out, `netra-collector-${triple}.exe`))
console.log(`collector staged for ${triple}`)
