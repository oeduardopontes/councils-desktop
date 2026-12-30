import { useState, type FormEvent } from "react";
import type { Bootstrap, CreatedTurn } from "../lib/types";
import { api } from "../lib/ipc";
import { CouncilMark, Seal } from "../components/Seal";

function formatDate(value: string): string {
  return new Intl.DateTimeFormat("en", { month: "short", day: "numeric" }).format(new Date(value));
}

export function Table({
  bootstrap,
  onCreated,
  onOpenSession,
  onSettings,
  onRefresh,
}: {
  bootstrap: Bootstrap;
  onCreated: (created: CreatedTurn) => void;
  onOpenSession: (sessionId: string) => void;
  onSettings: () => void;
  onRefresh: () => void;
}) {
  const [question, setQuestion] = useState("");
  const [context, setContext] = useState("");
  const [contextOpen, setContextOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const council = bootstrap.council;
  const personas = council?.personas ?? bootstrap.personas.slice(0, 3);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (busy) return;
    if (question.trim().length < 8) {
      setError("Ask a real question — at least a sentence.");
      return;
    }
    setBusy(true);
    setError("");
    try {
      const created = await api.createSession(question.trim(), context.trim());
      setQuestion("");
      setContext("");
      onRefresh();
      onCreated(created);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
      setBusy(false);
    }
  }

  return (
    <div className="min-h-screen">
      <header className="border-b border-line">
        <div className="container-page flex h-[62px] items-center justify-between gap-6">
          <div className="flex items-center gap-8">
            <span className="flex items-center gap-2.5">
              <CouncilMark size={21} />
              <span className="text-[18px] font-semibold tracking-[-0.03em]">
                councils<span className="text-cobalt">.</span>
              </span>
            </span>
            <span className="hidden text-[13px] text-muted sm:inline">The table</span>
          </div>
          <div className="flex items-center gap-5">
            <span className="hidden text-[12.5px] text-muted sm:inline">{bootstrap.profile?.name}</span>
            <button type="button" onClick={onSettings} className="label transition-colors hover:text-ink">
              Settings
            </button>
          </div>
        </div>
      </header>

      <main className="container-page py-10 md:py-14">
        <div className="flex flex-col gap-5 border-b border-line pb-8 md:flex-row md:items-end md:justify-between">
          <div>
            <p className="label">Your council</p>
            <h1 className="display mt-3 text-[52px] md:text-[62px]">{council?.name ?? "The Long View"}</h1>
            <p className="mt-3 max-w-[56ch] text-[15.5px] leading-relaxed text-muted">
              {council?.description ??
                "Three older voices for decisions that keep you up at night."}
            </p>
          </div>
          <div className="flex items-center gap-3">
            {personas.map((persona) => (
              <Seal key={persona.id} name={persona.name} accent={persona.accent} size={32} />
            ))}
          </div>
        </div>

        {bootstrap.persona_problems.length > 0 ? (
          <div role="alert" className="mt-6 border-l-2 border-dissent bg-dissent/5 px-4 py-3 text-[13.5px] text-dissent">
            <p>Some councillor files could not be read. The rest of the council still works.</p>
            <ul className="mt-1.5 list-disc pl-5">
              {bootstrap.persona_problems.map((problem) => (
                <li key={problem}>{problem}</li>
              ))}
            </ul>
          </div>
        ) : null}

        <div className="mt-8 grid gap-10 lg:grid-cols-[1fr_320px]">
          <div>
            <form onSubmit={submit} className="border border-line bg-surface p-5">
              <label className="label" htmlFor="question">
                Ask the table
              </label>
              <textarea
                id="question"
                value={question}
                onChange={(event) => setQuestion(event.target.value)}
                rows={3}
                maxLength={4000}
                placeholder="What are you actually deciding?"
                className="mt-3 w-full resize-none bg-transparent font-serif text-[24px] leading-[1.3] tracking-[-0.01em] outline-none placeholder:text-muted"
              />
              {contextOpen ? (
                <textarea
                  value={context}
                  onChange={(event) => setContext(event.target.value)}
                  rows={2}
                  maxLength={4000}
                  placeholder="Context the council should know: numbers, constraints, what you have already tried."
                  className="mt-2 w-full resize-y border-t border-line bg-transparent pt-3 text-[13.5px] leading-relaxed outline-none placeholder:text-muted"
                />
              ) : null}
              {error ? <p className="mt-3 text-[13px] text-dissent">{error}</p> : null}
              <div className="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-line pt-4">
                <button
                  type="button"
                  onClick={() => setContextOpen((open) => !open)}
                  className="label transition-colors hover:text-ink"
                >
                  {contextOpen ? "− Context" : "+ Add context"}
                </button>
                <button type="submit" className="btn btn-primary" disabled={busy}>
                  {busy ? "Opening…" : "Convene →"}
                </button>
              </div>
            </form>
            <p className="mt-3 text-[12px] leading-relaxed text-muted">
              Every session is saved locally. The council answers in parallel, then one rebuttal each,
              then a clerk maps the room.
            </p>

            <section className="mt-10">
              <div className="mb-4 flex items-baseline justify-between border-t border-line pt-4">
                <h2 className="text-[15px] font-medium">Sessions at this table</h2>
                <span className="label">
                  {bootstrap.sessions.length === 0 ? "None yet" : bootstrap.sessions.length}
                </span>
              </div>
              {bootstrap.sessions.length === 0 ? (
                <p className="border-t border-line py-5 text-[13.5px] text-muted">
                  No sessions yet. The chairs are empty.
                </p>
              ) : (
                <ul className="border-t border-line">
                  {bootstrap.sessions.map((session) => (
                    <li key={session.id}>
                      <button
                        type="button"
                        onClick={() => onOpenSession(session.id)}
                        className="group block w-full border-b border-line py-4 text-left"
                      >
                        <div className="flex items-center justify-between gap-4">
                          <span className="font-mono text-[11px] uppercase tracking-[0.1em] text-muted">
                            {formatDate(session.created_at)} · {session.turns}{" "}
                            {session.turns === 1 ? "round" : "rounds"}
                          </span>
                          <span className="text-[12px] text-muted transition-transform duration-200 group-hover:translate-x-0.5">
                            →
                          </span>
                        </div>
                        <p className="mt-1.5 font-serif text-[21px] leading-snug transition-colors group-hover:text-cobalt">
                          {session.title}
                        </p>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </section>
          </div>

          <aside className="space-y-8">
            <section className="border border-line bg-surface">
              <div className="border-b border-line px-5 py-3">
                <p className="label">The seats</p>
              </div>
              <ul>
                {personas.map((persona, index) => (
                  <li key={persona.id} className="border-b border-line last:border-b-0">
                    <div className="flex gap-3 px-5 py-4">
                      <span className="mt-0.5 font-mono text-[11px] text-muted">
                        {String(index + 1).padStart(2, "0")}
                      </span>
                      <div>
                        <p className="text-[13.5px] font-medium">{persona.name}</p>
                        <p className="mt-0.5 text-[12px] leading-snug text-muted">{persona.headline}</p>
                        <p className="mt-1.5 text-[12px] leading-snug text-ink-soft">{persona.one_liner}</p>
                      </div>
                    </div>
                  </li>
                ))}
              </ul>
            </section>

            <section className="border border-line bg-paper-deep/40 p-5">
              <p className="label">Local edition</p>
              <p className="mt-2 text-[12.5px] leading-relaxed text-muted">
                Your profile, sessions, and key stay on this Mac. The only network call is to Gemini.
              </p>
              <div className="mt-4 flex items-center justify-between">
                <span className="font-mono text-[10px] uppercase tracking-[0.1em] text-muted">
                  v{bootstrap.version}
                </span>
                <span className={`label ${bootstrap.mock ? "!text-brass" : "!text-agree"}`}>
                  {bootstrap.mock ? "Demo" : "Gemini"}
                </span>
              </div>
            </section>
          </aside>
        </div>
      </main>
    </div>
  );
}
