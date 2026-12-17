import { Outlet } from 'react-router'
import { isTauri } from '../lib/ipc'
import { ShellEvents } from './ShellEvents'
import { Sidebar } from './Sidebar'

export function Layout() {
  return (
    <div className="flex h-full">
      <ShellEvents />
      <Sidebar />
      <main className="min-w-0 flex-1 overflow-y-auto">
        {isTauri() ? (
          <Outlet />
        ) : (
          <div role="alert" className="m-8 rounded-card border border-warning/40 p-4 text-warning">
            Netra must run inside its desktop window; this browser preview has no access to the collector or
            database.
          </div>
        )}
      </main>
    </div>
  )
}
