import { useState, type FormEvent } from "react";
import type { Bootstrap } from "../lib/types";
import { api } from "../lib/ipc";
import { CouncilMark } from "../components/Seal";

export function Onboarding({ bootstrap, onDone }: { bootstrap: Bootstrap; onDone: () => void }) {
  const [name, setName] = useState(bootstrap.profile?.name ?? "");
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function submit(event: FormEvent) {
    event.preventDefault();
    setError("");
    if (!name.trim()) {
      setError("Tell the table what to call you.");
      return;
    }
    if (!bootstrap.mock && !key.trim()) {
      setError("Paste a Gemini API key to open the table.");
      return;
    }
    setBusy(true);
    try {
      if (!bootstrap.mock && key.trim()) {
        await api.saveApiKey(key.trim());
      }
      await api.saveProfile(name.trim());
      onDone();
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
      setBusy(false);
    }
  }

  return (
    <div className="grid min-h-screen lg:grid-cols-[1.05fr_0.95fr]">
      <aside className="relative hidden overflow-hidden bg-ink p-12 text-paper lg:flex lg:flex-col">
        <div className="flex items-center gap-2.5">
          <CouncilMark size={22} className="text-paper" />
          <span className="text-[19px] font-semibold tracking-[-0.03em] text-paper">
            councils<span className="text-brass-light">.</span>
          </span>
        </div>
        <div className="pointer-events-none absolute -bottom-52 -right-40 text-paper/[0.12]">
          <svg width="620" height="620" viewBox="0 0 620 620" fill="none" aria-hidden="true">
            <circle cx="310" cy="310" r="268" stroke="currentColor" strokeWidth="1" />
            <circle cx="310" cy="42" r="4" fill="#1f36d6" />
            <circle cx="542" cy="444" r="4" fill="currentColor" />
            <circle cx="78" cy="444" r="4" fill="currentColor" />
          </svg>
        </div>
        <div className="relative mt-auto max-w-[520px] pb-4">
          <p className="label !text-paper/65">Private council · local edition</p>
          <blockquote className="display mt-6 text-[46px] !leading-[1.04] text-paper">
            The point is not consensus. It is the objection you would not have raised yourself.
          </blockquote>
          <p className="mt-8 border-t border-paper/15 pt-5 text-[13px] leading-relaxed text-paper/65">
            Everything stays on this Mac. Your key lives in a private file. Your sessions live in a local
            SQLite file.
          </p>
        </div>
      </aside>

      <main className="flex min-h-screen flex-col px-6 py-8 sm:px-12">
        <div className="lg:hidden">
          <div className="flex items-center gap-2.5">
            <CouncilMark size={22} />
            <span className="text-[19px] font-semibold tracking-[-0.03em]">
              councils<span className="text-cobalt">.</span>
            </span>
          </div>
        </div>

        <div className="mx-auto flex w-full max-w-[420px] flex-1 flex-col justify-center py-12">
          <p className="label">First run</p>
          <h1 className="display mt-4 text-[46px]">Take your seat.</h1>
          <p className="mt-4 text-[15px] leading-relaxed text-muted">
            Two things and you are in: what to call you, and a Gemini key for the council to think
            with.
          </p>

          {bootstrap.mock ? (
            <p className="mt-6 border-l-2 border-brass bg-brass/5 px-3 py-2.5 text-[12.5px] leading-relaxed text-ink-soft">
              Demo mode is on for this debug build. No key is required; answers are generated from
              the persona profiles.
            </p>
          ) : null}

          <form onSubmit={submit} className="mt-8 space-y-5">
            {error ? (
              <p className="border-l-2 border-dissent bg-dissent/5 px-3 py-2.5 text-[13.5px] text-dissent" role="alert">
                {error}
              </p>
            ) : null}

            <label className="block">
              <span className="field-label">Your name</span>
              <input
                className="field"
                value={name}
                onChange={(event) => setName(event.target.value)}
                placeholder="What should the table call you?"
                autoFocus
              />
            </label>

            <label className="block">
              <span className="field-label">Gemini API key</span>
              <input
                className="field"
                type="password"
                value={key}
                onChange={(event) => setKey(event.target.value)}
                placeholder={bootstrap.mock ? "Optional in demo mode" : "Paste your key"}
                autoComplete="off"
              />
              <span className="mt-1.5 block text-[12px] leading-snug text-muted">
                Stored in a user-only file on this Mac. No Keychain prompts.
              </span>
            </label>

            <button type="submit" className="btn btn-primary w-full" disabled={busy}>
              {busy ? "Testing the key…" : bootstrap.mock ? "Open the demo table" : "Test key and open the table"}
            </button>
          </form>

          {!bootstrap.mock ? (
            <button
              type="button"
              className="mt-3 text-center text-[12px] text-muted transition-colors hover:text-ink"
              onClick={() => void api.openExternal("https://aistudio.google.com/apikey")}
            >
              Get a Gemini key →
            </button>
          ) : null}

          <p className="mt-10 border-t border-line pt-5 text-[12px] leading-relaxed text-muted">
            No account. No email. No password. This app does not phone home except to Gemini when
            you ask the council.
          </p>
        </div>
      </main>
    </div>
  );
}
