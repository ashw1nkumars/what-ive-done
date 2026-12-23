export function EmptyState() {
  return (
    <div className="state" role="status">
      <h2>No sessions recorded yet</h2>
      <ol className="steps3">
        <li>
          <code>wid init --local</code>
          <span>in your project, to install the hooks</span>
        </li>
        <li>
          <span>Use Claude Code as usual</span>
        </li>
        <li>
          <span>Reload this page to replay the session</span>
        </li>
      </ol>
    </div>
  );
}

export function Unreachable({ message, onRetry }: { message: string; onRetry: () => void }) {
  return (
    <div className="state" role="alert">
      <h2>Cannot reach wid serve</h2>
      <p>
        Start it with <code>wid serve</code> in your project, then retry.
      </p>
      <p className="detail-line">{message}</p>
      <button type="button" className="btn" onClick={onRetry}>
        Retry
      </button>
    </div>
  );
}

export function MainSkeleton() {
  return <div className="skel band-skel" aria-hidden="true" />;
}
