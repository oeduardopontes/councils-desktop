import type { Persona, Synthesis } from "../lib/types";
import { Seal } from "./Seal";

export type ReplyState = "waiting" | "streaming" | "done" | "error";

export interface ReplyView {
  persona: Persona;
  content: string;
  state: ReplyState;
  error?: string;
}

function wordCount(text: string): number {
  return text.trim() ? text.trim().split(/\s+/).length : 0;
}

function ReplyCard({
  reply,
  variant = "opening",
}: {
  reply: ReplyView;
  variant?: "opening" | "rebuttal";
}) {
  const { persona, content, state, error } = reply;

  return (
    <div
      className={`flex flex-col border border-line ${
        variant === "rebuttal" ? "bg-paper-deep/30" : "bg-surface"
      }`}
    >
      <div className="flex items-start gap-3 border-b border-line px-4 py-3.5">
        <Seal name={persona.name} accent={persona.accent} size={34} />
        <div className="min-w-0 flex-1">
          <p className="truncate text-[14px] font-medium leading-tight">{persona.name}</p>
          <p className="mt-0.5 truncate text-[12px] text-muted">{persona.headline}</p>
        </div>
        <span className="mt-1 flex shrink-0 items-center gap-1.5">
          {state === "streaming" ? (
            <>
              <span className="size-1.5 animate-pulse rounded-full bg-cobalt" />
              <span className="label !text-[12px] !text-cobalt">speaking</span>
            </>
          ) : null}
          {state === "error" ? (
            <span className="label !text-[12px] !text-dissent">
              {variant === "rebuttal" ? "no response" : "unreached"}
            </span>
          ) : null}
          {variant === "rebuttal" && state === "done" ? <span className="label !text-[12px]">in reply</span> : null}
        </span>
      </div>

      <div className="flex-1 px-4 py-4">
        {state === "waiting" ? (
          <div className="space-y-2.5 pt-1" aria-label="Waiting for the councillor">
            <div className="shimmer h-2.5 w-full rounded-sm" />
            <div className="shimmer h-2.5 w-[92%] rounded-sm" />
            <div className="shimmer h-2.5 w-[78%] rounded-sm" />
            <div className="shimmer h-2.5 w-[85%] rounded-sm" />
          </div>
        ) : null}

        {state === "error" ? (
          <div>
            <p className="text-[13px] leading-relaxed text-dissent">{error || "This voice could not be reached."}</p>
            {variant === "opening" ? (
              <p className="mt-2 text-[12px] text-muted">Check your model settings, then try again.</p>
            ) : null}
          </div>
        ) : null}

        {state !== "error" && state !== "waiting" ? (
          <p className={`prose-council ${state === "streaming" ? "caret" : ""}`}>{content}</p>
        ) : null}
      </div>

      {state === "done" ? (
        <div className="flex items-center justify-between border-t border-line px-4 py-2">
          <span className="font-mono text-[12px] text-muted">{wordCount(content)} words</span>
          <span className="label !text-[12px]">{variant === "rebuttal" ? "after the room" : "in character"}</span>
        </div>
      ) : null}
    </div>
  );
}

export interface TurnView {
  id: string;
  index_no: number;
  question: string;
  context: string;
  replies: ReplyView[];
  rebuttals: ReplyView[];
  synthesis: Synthesis | null;
  synthesisState?: "idle" | "thinking" | "rebuttal" | "done" | "error";
  synthesisError?: string;
}

export function SynthesisPanel({
  synthesis,
  state = "done",
  error,
}: {
  synthesis: Synthesis | null;
  state?: "idle" | "thinking" | "rebuttal" | "done" | "error";
  error?: string;
}) {
  if (state === "error") {
    return (
      <div className="mt-8 border-t-2 border-dissent/60 pt-5">
        <p className="label">The clerk</p>
        <p className="mt-2 text-[14px] text-dissent">{error || "The clerk could not finish the synthesis."}</p>
      </div>
    );
  }

  if (state === "rebuttal") {
    return (
      <div className="mt-8 border-t-2 border-line pt-5">
        <div className="flex items-center justify-between">
          <p className="label">The sense of the room</p>
          <span className="label !text-cobalt">the room is responding…</span>
        </div>
        <p className="mt-4 text-[13px] text-muted">
          The councillors have heard each other. The clerk will read the room once the rebuttals are in.
        </p>
      </div>
    );
  }

  if (!synthesis || state === "thinking" || state === "idle") {
    return (
      <div className="mt-8 border-t-2 border-line pt-5">
        <div className="flex items-center justify-between">
          <p className="label">The sense of the room</p>
          {state === "thinking" ? <span className="label !text-cobalt">reading…</span> : null}
        </div>
        {state === "thinking" ? (
          <div className="mt-5 space-y-3" aria-live="polite">
            <div className="shimmer h-3 w-[88%] rounded-sm" />
            <div className="shimmer h-3 w-[95%] rounded-sm" />
            <div className="shimmer h-3 w-[64%] rounded-sm" />
          </div>
        ) : (
          <p className="mt-4 text-[13px] text-muted">
            Once every voice has spoken, the clerk maps the agreement, the fault lines, and the
            sharpest objection.
          </p>
        )}
      </div>
    );
  }

  return (
    <section className="mt-8 border-t-2 border-ink pt-5" aria-label="Synthesis">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="label">The sense of the room</p>
        <p className="label">
          Confidence <span className="text-ink">{synthesis.confidence}</span>
        </p>
      </div>

      <p className="mt-4 max-w-[72ch] font-serif text-[26px] leading-[1.32] tracking-[-0.015em]">
        {synthesis.recommendation}
      </p>

      <div className="mt-8 grid gap-8 border-t border-line pt-6 sm:grid-cols-2">
        <div>
          <p className="label mb-3">Where they agree</p>
          <ul className="space-y-2.5">
            {synthesis.consensus.map((item) => (
              <li key={item} className="flex gap-2.5 text-[14px] leading-relaxed text-ink-soft">
                <span className="mt-[8px] size-1 shrink-0 rounded-full bg-agree" />
                {item}
              </li>
            ))}
          </ul>
        </div>
        <div>
          <p className="label mb-3">Fault lines</p>
          <div className="space-y-4">
            {synthesis.disagreements.map((item) => (
              <div key={item.issue}>
                <p className="text-[13px] font-medium leading-snug">{item.issue}</p>
                {item.between.length > 0 ? (
                  <p className="mt-0.5 font-mono text-[12px] uppercase tracking-[0.1em] text-muted">
                    {item.between.join(" / ")}
                  </p>
                ) : null}
                <p className="mt-1 text-[13px] leading-relaxed text-muted">{item.positions}</p>
              </div>
            ))}
            {synthesis.disagreements.length === 0 ? (
              <p className="text-[13px] text-muted">No real disagreement — which is its own warning.</p>
            ) : null}
          </div>
        </div>
      </div>

      {synthesis.movements.length > 0 ? (
        <div className="mt-8 border-t border-line pt-6">
          <p className="label mb-3">What moved</p>
          <ul className="grid gap-2.5 sm:grid-cols-2">
            {synthesis.movements.map((item) => (
              <li key={item} className="flex gap-2.5 text-[14px] leading-relaxed text-ink-soft">
                <span className="mt-[8px] size-1 shrink-0 rounded-full bg-cobalt" />
                {item}
              </li>
            ))}
          </ul>
        </div>
      ) : null}

      {synthesis.sharpest_objection ? (
        <blockquote className="mt-8 border-l-2 border-dissent pl-5">
          <p className="label mb-1.5">Sharpest objection</p>
          <p className="max-w-[66ch] font-serif text-[20px] italic leading-snug text-ink">
            {synthesis.sharpest_objection}
          </p>
        </blockquote>
      ) : null}

      <div className="mt-8 grid gap-8 border-t border-line pt-6 sm:grid-cols-2">
        <div>
          <p className="label mb-3">What to do next</p>
          <ol className="space-y-2">
            {synthesis.next_actions.map((item, index) => (
              <li key={item} className="grid grid-cols-[22px_1fr] gap-2 text-[14px] leading-relaxed text-ink-soft">
                <span className="font-mono text-[12px] text-muted">{String(index + 1).padStart(2, "0")}</span>
                {item}
              </li>
            ))}
          </ol>
        </div>
        <div>
          <p className="label mb-3">Left unsettled</p>
          <ul className="space-y-2">
            {synthesis.open_questions.map((item) => (
              <li key={item} className="flex gap-2.5 text-[14px] leading-relaxed text-muted">
                <span className="mt-[8px] size-1 shrink-0 rounded-full bg-line-strong" />
                {item}
              </li>
            ))}
          </ul>
        </div>
      </div>
    </section>
  );
}

export function TurnBlock({ turn }: { turn: TurnView }) {
  return (
    <article className="animate-rise border-b border-line pb-12 last:border-b-0 last:pb-0">
      <div className="grid gap-4 sm:grid-cols-[76px_1fr]">
        <span className="label whitespace-nowrap pt-2">Round {String(turn.index_no + 1).padStart(2, "0")}</span>
        <div>
          <h2 className="max-w-[40ch] font-serif text-[30px] leading-[1.22] tracking-[-0.015em] md:text-[33px]">
            {turn.question}
          </h2>
          {turn.context ? (
            <p className="mt-4 max-w-[70ch] border-l border-line pl-4 text-[13px] leading-relaxed text-muted">
              {turn.context}
            </p>
          ) : null}
        </div>
      </div>

      <div className="mt-7 grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
        {turn.replies.map((reply) => (
          <ReplyCard key={reply.persona.id} reply={reply} />
        ))}
      </div>

      {turn.rebuttals.length > 0 ? (
        <section className="mt-10 border-t border-line pt-6" aria-label="Rebuttals">
          <div className="mb-4 flex flex-wrap items-baseline justify-between gap-2">
            <p className="label">Round 02 · The room responds</p>
            <p className="label">One rebuttal each</p>
          </div>
          <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
            {turn.rebuttals.map((reply) => (
              <ReplyCard key={reply.persona.id} reply={reply} variant="rebuttal" />
            ))}
          </div>
        </section>
      ) : null}

      <SynthesisPanel synthesis={turn.synthesis} state={turn.synthesisState ?? "done"} error={turn.synthesisError} />
    </article>
  );
}
