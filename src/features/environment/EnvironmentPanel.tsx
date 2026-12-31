import type { AppError, Environment, ToolStatus } from "@/api";
import { EvaStatusPlate } from "@/components/evangelion/sync/status-plate";
import { Button } from "@/components/ui";

export function ErrorText({ error }: { error: AppError }) {
  return (
    <div>
      {error.hint ? <p>{error.hint}</p> : null}
      <p className="app-mono app-muted text-xs break-words whitespace-pre-wrap">{error.message}</p>
    </div>
  );
}

function Row({ name, status }: { name: string; status: ToolStatus }) {
  return (
    <tr>
      <td>{name}</td>
      <td>
        <EvaStatusPlate
          live={false}
          tone={status.ok ? "ok" : "alert"}
          label={status.ok ? "READY" : "UNAVAILABLE"}
        />
      </td>
      <td className="app-mono">
        {status.ok ? status.version : status.problem ? <ErrorText error={status.problem} /> : null}
      </td>
    </tr>
  );
}

export function EnvironmentPanel({
  environment,
  checking,
  onRetry,
}: {
  environment: Environment;
  checking: boolean;
  onRetry: () => void;
}) {
  return (
    <section className="app-panel mx-auto mt-8 w-full max-w-3xl p-6">
      <h2 className="m-0 text-lg">
        {environment.engine.ok ? "Environment" : "Docker is not available"}
      </h2>
      {environment.engine.ok ? null : (
        <p className="app-muted">
          Start Docker. This screen checks again every few seconds and carries on by itself.
        </p>
      )}
      <p className="app-mono app-muted text-xs break-all">Endpoint: {environment.endpoint}</p>
      <div className="eu-table-wrap my-4">
        <table className="eu-table">
          <thead>
            <tr>
              <th>Component</th>
              <th>State</th>
              <th>Version or problem</th>
            </tr>
          </thead>
          <tbody>
            <Row name="Docker Engine" status={environment.engine} />
            <Row name="Docker CLI" status={environment.cli} />
            <Row name="Compose v2" status={environment.compose} />
            <Row name="Git" status={environment.git} />
          </tbody>
        </table>
      </div>
      <Button variant="primary" onClick={onRetry} disabledReason={checking ? "Checking now" : null}>
        {checking ? "Checking..." : "Check again"}
      </Button>
    </section>
  );
}
