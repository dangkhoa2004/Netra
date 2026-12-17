import { Outlet } from 'react-router'
import { t } from '../lib/i18n'
import { isTauri } from '../lib/ipc'
import { SeasonArt } from './SeasonArt'
import { ShellEvents } from './ShellEvents'
import { TitleBar } from './TitleBar'
import { Sidebar } from './Sidebar'

export function Layout() {
  return (
    <div className="flex h-full flex-col">
      <TitleBar />
      <div className="flex min-h-0 flex-1">
        <ShellEvents />
        <SeasonArt />
        <Sidebar />
        <main className="relative z-10 min-w-0 flex-1 overflow-y-auto">
          {isTauri() ? (
            <Outlet />
          ) : (
            <div role="alert" className="m-8 rounded-card border border-warning/40 p-4 text-warning">
              {t(
                'Netra must run inside its desktop window; this browser preview has no access to the collector or database.',
              )}
            </div>
          )}
        </main>
      </div>
    </div>
  )
}
