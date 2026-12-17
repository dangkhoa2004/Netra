import { useRouteError } from 'react-router'

export function RouteError() {
  const err = useRouteError()
  const message = err instanceof Error ? err.message : 'Unknown error'
  return (
    <div role="alert" className="m-8 rounded-card border border-danger/40 bg-surface p-6">
      <h1 className="mb-2 text-lg font-semibold text-danger">Something went wrong</h1>
      <p className="mb-4 text-fg-2">{message}</p>
      <button
        type="button"
        onClick={() => window.location.reload()}
        className="rounded-md bg-elevated px-3 py-1.5 hover:bg-border"
      >
        Reload
      </button>
    </div>
  )
}
