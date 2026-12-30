import { useEffect, useRef, useState, type FormEvent } from "react";
import type {
  CouncilEvent,
  Council,
  Persona,
  SessionDetail,
  Synthesis,
  Turn,
} from "../lib/types";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { api, onCouncilEvent } from "../lib/ipc";
import { Seal } from "../components/Seal";
import { TurnBlock, type ReplyState, type ReplyView, type TurnView } from "../components/TurnBlock";

interface Live {
  turnId: string;
  texts: Record<string, string>;
  states: Record<string, ReplyState>;
  errors: Record<string, string>;
  rebuttalIds: string[];
  rebuttalTexts: Record<string, string>;
  rebuttalStates: Record<string, ReplyState>;
  rebuttalErrors: Record<string, string>;
  synthesis: Synthesis | null;
  phase: "streaming" | "rebuttal" | "thinking" | "done" | "error";
  synthesisError?: string;
}

function formatDate(value: string): string {
  return new Intl.DateTimeFormat("en", {
    month: "long",
    day: "numeric",
    year: "numeric",
  }).format(new Date(value));
}

function savedReply(persona: Persona, reply: { content: string } | undefined): ReplyView | null {
  return reply ? { persona, content: reply.content, state: "done" } : null;
}

export function viewFor(turn: Turn, personas: Persona[], live: Live | null): TurnView {
  if (live && live.turnId === turn.id) {
    const replies: ReplyView[] = personas.map((persona) => ({
      persona,
      content: live.texts[persona.id] ?? "",
      state: live.states[persona.id] ?? "waiting",
      error: live.errors[persona.id],
    }));
    const rebuttals: ReplyView[] =
      live.phase === "streaming"
        ? []
        : live.rebuttalIds.map((id) => {
            const persona = personas.find((item) => item.id === id)!;
            return {
              persona,
              content: live.rebuttalTexts[id] ?? "",
              state: live.rebuttalStates[id] ?? "waiting",
              error: live.rebuttalErrors[id],
            };
          });
    return {
      id: turn.id,
      index_no: turn.index_no,
      question: turn.question,
      context: turn.context,
      replies,
      rebuttals,
      synthesis: live.synthesis ?? turn.synthesis,
      synthesisState:
        live.phase === "rebuttal"
          ? "rebuttal"
          : live.phase === "thinking"
            ? "thinking"
            : live.phase === "error"
              ? "error"
              : live.synthesis
                ? "done"
                : "idle",
      synthesisError: live.synthesisError,
    };
  }

  const replies = personas
    .map((persona) =>
      savedReply(
        persona,
        turn.replies.find((reply) => reply.persona_id === persona.id),
      ),
    )
    .filter((reply): reply is ReplyView => Boolean(reply));
  // Only finished rebuttals are saved. Once the clerk has answered, a councillor who
  // took part but has none gave no response, so say that instead of hiding them.
  const secondRoundOver = Boolean(turn.synthesis) && replies.length > 1;
  const rebuttals = replies
    .map(({ persona }) => {
      const saved = savedReply(
        persona,
        turn.rebuttals.find((reply) => reply.persona_id === persona.id),
      );
      if (saved || !secondRoundOver) return saved;
      return { persona, content: "", state: "error", error: "No response in this round." } as ReplyView;
    })
    .filter((reply): reply is ReplyView => Boolean(reply));

  return {
    id: turn.id,
    index_no: turn.index_no,
    question: turn.question,
    context: turn.context,
    replies,
    rebuttals,
    synthesis: turn.synthesis,
    synthesisState: turn.synthesis ? "done" : replies.length > 0 ? "error" : "idle",
    synthesisError:
      replies.length > 0 && !turn.synthesis ? "The synthesis did not finish. Retry this round." : undefined,
  };
}

export function Session({
  sessionId,
  pendingTurnId,
  council,
  onBack,
}: {
  sessionId: string;
  pendingTurnId: string | null;
  council: Council | null;
  onBack: () => void;
}) {
  const personas = council?.personas ?? [];
  const [detail, setDetail] = useState<SessionDetail | null>(null);
  const [live, setLive] = useState<Live | null>(null);
  const [error, setError] = useState("");
  const [question, setQuestion] = useState("");
  const [context, setContext] = useState("");
  const [contextOpen, setContextOpen] = useState(false);
  const [askBusy, setAskBusy] = useState(false);
  const currentTurn = useRef<string | null>(null);
  const started = useRef(new Set<string>());

  async function refresh(expected?: string) {
    try {
      const fresh = await api.getSession(sessionId);
      if (!fresh) return;
      if (expected && currentTurn.current !== expected) return;
      setDetail(fresh);
      setLive(null);
    } catch {
      // Keep the streamed state visible if the refresh fails.
    }
  }

  async function run(turnId: string) {
    currentTurn.current = turnId;
    setError("");
    const texts: Record<string, string> = {};
    const states: Record<string, ReplyState> = {};
    const errors: Record<string, string> = {};
    personas.forEach((persona) => {
      states[persona.id] = "waiting";
    });
    setLive({
      turnId,
      texts,
      states,
      errors,
      rebuttalIds: [],
      rebuttalTexts: {},
      rebuttalStates: {},
      rebuttalErrors: {},
      synthesis: null,
      phase: "streaming",
    });
    try {
      await api.runTurn(turnId);
    } catch (caught) {
      const message = caught instanceof Error ? caught.message : String(caught);
      setError(message);
      setLive((current) =>
        current ? { ...current, phase: "error", synthesisError: message } : current,
      );
    }
  }

  useEffect(() => {
    let cancelled = false;
    setDetail(null);
    setLive(null);
    setError("");
    api
      .getSession(sessionId)
      .then((fresh) => {
        if (!cancelled) setDetail(fresh);
      })
      .catch((caught) => {
        if (!cancelled) setError(caught instanceof Error ? caught.message : String(caught));
      });
    return () => {
      cancelled = true;
    };
  }, [sessionId]);

  useEffect(() => {
    let unlisten: UnlistenFn | null = null;
    let cancelled = false;

    function handle(event: CouncilEvent) {
      if (event.turnId !== currentTurn.current) return;
      if (event.type === "persona_start") {
        setLive((current) =>
          current
            ? { ...current, states: { ...current.states, [event.personaId]: "streaming" } }
            : current,
        );
      }
      if (event.type === "persona_delta") {
        setLive((current) => {
          if (!current) return current;
          const text = (current.texts[event.personaId] ?? "") + event.text;
          return {
            ...current,
            texts: { ...current.texts, [event.personaId]: text },
            states: { ...current.states, [event.personaId]: "streaming" },
          };
        });
      }
      if (event.type === "persona_done") {
        setLive((current) =>
          current
            ? { ...current, states: { ...current.states, [event.personaId]: "done" } }
            : current,
        );
      }
      if (event.type === "persona_error") {
        setLive((current) =>
          current
            ? {
                ...current,
                states: { ...current.states, [event.personaId]: "error" },
                errors: { ...current.errors, [event.personaId]: event.message },
              }
            : current,
        );
      }
      if (event.type === "rebuttal_start") {
        setLive((current) =>
          current
            ? {
                ...current,
                phase: "rebuttal",
                rebuttalIds: event.personaIds,
                rebuttalStates: Object.fromEntries(
                  event.personaIds.map((id) => [id, "waiting" as ReplyState]),
                ),
              }
            : current,
        );
      }
      if (event.type === "rebuttal_persona_start") {
        setLive((current) =>
          current
            ? {
                ...current,
                rebuttalStates: { ...current.rebuttalStates, [event.personaId]: "streaming" },
              }
            : current,
        );
      }
      if (event.type === "rebuttal_delta") {
        setLive((current) => {
          if (!current) return current;
          const text = (current.rebuttalTexts[event.personaId] ?? "") + event.text;
          return {
            ...current,
            rebuttalTexts: { ...current.rebuttalTexts, [event.personaId]: text },
            rebuttalStates: { ...current.rebuttalStates, [event.personaId]: "streaming" },
          };
        });
      }
      if (event.type === "rebuttal_done") {
        setLive((current) =>
          current
            ? {
                ...current,
                rebuttalStates: { ...current.rebuttalStates, [event.personaId]: "done" },
              }
            : current,
        );
      }
      if (event.type === "rebuttal_error") {
        setLive((current) =>
          current
            ? {
                ...current,
                rebuttalStates: { ...current.rebuttalStates, [event.personaId]: "error" },
                rebuttalErrors: { ...current.rebuttalErrors, [event.personaId]: event.message },
              }
            : current,
        );
      }
      if (event.type === "synthesis_start") {
        setLive((current) => (current ? { ...current, phase: "thinking" } : current));
      }
      if (event.type === "done") {
        const turnId = event.turnId;
        setLive((current) =>
          current ? { ...current, phase: "done", synthesis: event.synthesis } : current,
        );
        window.setTimeout(() => void refresh(turnId), 120);
      }
      if (event.type === "synthesis_error") {
        setLive((current) =>
          current
            ? { ...current, phase: "error", synthesisError: event.message }
            : current,
        );
        setError(event.message);
      }
    }

    onCouncilEvent(handle).then((stop) => {
      if (cancelled) stop();
      else unlisten = stop;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [sessionId]);

  useEffect(() => {
    if (!detail || !pendingTurnId) return;
    if (started.current.has(pendingTurnId)) return;
    if (!detail.turns.some((turn) => turn.id === pendingTurnId)) return;
    started.current.add(pendingTurnId);
    void run(pendingTurnId);
    // run is intentionally stable for this mount.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [detail, pendingTurnId]);

  async function ask(event: FormEvent) {
    event.preventDefault();
    if (askBusy || live) return;
    const clean = question.trim();
    if (clean.length < 3) return;
    setAskBusy(true);
    setError("");
    try {
      const turnId = await api.createTurn(sessionId, clean, context);
      const fresh = await api.getSession(sessionId);
      if (fresh) setDetail(fresh);
      setQuestion("");
      started.current.add(turnId);
      setAskBusy(false);
      await run(turnId);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
      setAskBusy(false);
    }
  }

  if (!detail) {
    return (
      <div className="grid min-h-screen place-items-center">
        <p className="label">{error || "Opening the session…"}</p>
      </div>
    );
  }

  const incomplete = detail.turns.at(-1);
  const canRetry =
    incomplete && !live && !incomplete.synthesis && incomplete.replies.length > 0;

  return (
    <div className="min-h-screen">
      <header className="border-b border-line">
        <div className="container-page flex h-[62px] items-center justify-between gap-6">
          <button type="button" onClick={onBack} className="label inline-flex min-h-[36px] items-center hover:text-ink">
            ← The table
          </button>
          <span className="label">{council?.name ?? "The Long View"}</span>
        </div>
      </header>

      <main className="container-page py-10 md:py-12">
        <p className="label">Session</p>
        <h1 className="display mt-3 max-w-[30ch] text-[42px] md:text-[54px]">{detail.title}</h1>
        <div className="mt-5 flex flex-wrap items-center gap-x-5 gap-y-3 border-b border-line pb-7">
          {personas.map((persona) => (
            <span key={persona.id} className="flex items-center gap-2">
              <Seal name={persona.name} accent={persona.accent} size={26} />
              <span className="text-[12.5px] text-ink-soft">{persona.name}</span>
            </span>
          ))}
          <span className="label">Opened {formatDate(detail.created_at)}</span>
        </div>

        {error ? (
          <div className="mt-6 flex flex-wrap items-center justify-between gap-3 border-l-2 border-dissent bg-dissent/5 px-4 py-3">
            <p className="text-[13.5px] text-dissent">{error}</p>
            {incomplete ? (
              <button
                type="button"
                className="label !text-dissent hover:underline"
                onClick={() => void run(incomplete.id)}
              >
                Try again
              </button>
            ) : null}
          </div>
        ) : null}

        <div id="session-thread" className="mt-9 space-y-12">
          {detail.turns.map((turn) => (
            <TurnBlock key={turn.id} turn={viewFor(turn, personas, live)} />
          ))}
        </div>

        {canRetry && !live ? (
          <div className="mt-8 flex items-center justify-between border border-line bg-surface px-4 py-3">
            <p className="text-[13px] text-muted">This round did not finish.</p>
            <button type="button" className="btn btn-quiet !min-h-[34px] !text-[12px]" onClick={() => void run(incomplete.id)}>
              Retry
            </button>
          </div>
        ) : null}

        <form onSubmit={ask} className="mt-12 border-t border-line pt-8">
          <label className="label" htmlFor="follow-up">
            Continue the session
          </label>
          <textarea
            id="follow-up"
            value={question}
            onChange={(event) => setQuestion(event.target.value)}
            rows={2}
            maxLength={4000}
            disabled={Boolean(live)}
            placeholder="Push back, add a constraint, or ask what they would do next."
            className="mt-3 w-full resize-none border-b border-line bg-transparent pb-3 font-serif text-[22px] leading-snug tracking-[-0.01em] outline-none transition-colors placeholder:text-muted focus:border-ink disabled:opacity-50"
          />
          {contextOpen ? (
            <textarea
              value={context}
              onChange={(event) => setContext(event.target.value)}
              rows={2}
              maxLength={4000}
              disabled={Boolean(live)}
              placeholder="Context: numbers, constraints, what you have already tried."
              className="mt-3 w-full resize-y border border-line bg-surface p-3 text-[13.5px] leading-relaxed outline-none placeholder:text-muted"
            />
          ) : null}
          <div className="mt-4 flex flex-wrap items-center justify-between gap-3">
            <button
              type="button"
              onClick={() => setContextOpen((open) => !open)}
              className="label transition-colors hover:text-ink"
            >
              {contextOpen ? "− Context" : "+ Add context"}
            </button>
            <div className="flex items-center gap-4">
              {live ? <span className="label animate-pulse">The council is in session…</span> : null}
              <button type="submit" className="btn btn-primary" disabled={Boolean(live) || askBusy || question.trim().length < 3}>
                {askBusy ? "Adding…" : "Ask →"}
              </button>
            </div>
          </div>
        </form>
      </main>
    </div>
  );
}
