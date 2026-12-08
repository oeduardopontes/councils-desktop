import { useEffect, useState } from "react";
import type { Bootstrap, CreatedTurn } from "./lib/types";
import { api } from "./lib/ipc";
import { Onboarding } from "./screens/Onboarding";
import { Table } from "./screens/Table";
import { Session } from "./screens/Session";
import { Settings } from "./screens/Settings";
import { CouncilMark } from "./components/Seal";

type Screen =
  | { name: "table" }
  | { name: "session"; sessionId: string; pendingTurnId: string | null }
  | { name: "settings" };

export default function App() {
  const [bootstrap, setBootstrap] = useState<Bootstrap | null>(null);
  const [screen, setScreen] = useState<Screen>({ name: "table" });
  const [error, setError] = useState("");

  async function refresh() {
    try {
      const fresh = await api.bootstrap();
      setBootstrap(fresh);
      setError("");
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    }
  }

  useEffect(() => {
    void refresh();
  }, []);

  if (error) {
    return (
      <div className="grid min-h-screen place-items-center px-8">
        <div className="max-w-[520px] border border-line bg-surface p-8">
          <p className="label">Could not open the table</p>
          <p className="mt-3 text-[14px] leading-relaxed text-dissent">{error}</p>
          <button type="button" className="btn btn-quiet mt-5" onClick={() => void refresh()}>
            Try again
          </button>
        </div>
      </div>
    );
  }

  if (!bootstrap) {
    return (
      <div className="grid min-h-screen place-items-center">
        <div className="flex items-center gap-3 text-muted">
          <CouncilMark size={22} />
          <span className="label">Opening the table…</span>
        </div>
      </div>
    );
  }

  if (!bootstrap.profile || !bootstrap.has_key) {
    return <Onboarding bootstrap={bootstrap} onDone={() => void refresh()} />;
  }

  if (screen.name === "settings") {
    return (
      <Settings
        name={bootstrap.profile.name}
        version={bootstrap.version}
        onBack={() => setScreen({ name: "table" })}
        onSaved={() => void refresh()}
      />
    );
  }

  if (screen.name === "session") {
    return (
      <Session
        sessionId={screen.sessionId}
        pendingTurnId={screen.pendingTurnId}
        council={bootstrap.council}
        onBack={() => {
          setScreen({ name: "table" });
          void refresh();
        }}
      />
    );
  }

  function openCreated(created: CreatedTurn) {
    setScreen({
      name: "session",
      sessionId: created.session_id,
      pendingTurnId: created.turn_id,
    });
  }

  return (
    <Table
      bootstrap={bootstrap}
      onCreated={openCreated}
      onOpenSession={(sessionId) => setScreen({ name: "session", sessionId, pendingTurnId: null })}
      onSettings={() => setScreen({ name: "settings" })}
      onRefresh={() => void refresh()}
    />
  );
}
