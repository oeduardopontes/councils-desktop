import { useEffect, useState } from "react";
import type { SettingsView } from "../lib/types";
import { api } from "../lib/ipc";

export function Settings({
  name,
  version,
  onBack,
  onSaved,
}: {
  name: string;
  version: string;
  onBack: () => void;
  onSaved: () => void;
}) {
  const [settings, setSettings] = useState<SettingsView | null>(null);
  const [displayName, setDisplayName] = useState(name);
  const [model, setModel] = useState("");
  const [key, setKey] = useState("");
  const [models, setModels] = useState<string[]>([]);
  const [busy, setBusy] = useState("");
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    api
      .getSettings()
      .then((value) => {
        setSettings(value);
        setModel(value.model);
      })
      .catch((caught) => setError(caught instanceof Error ? caught.message : String(caught)));
  }, []);

  async function saveName() {
    setBusy("name");
    setError("");
    setMessage("");
    try {
      await api.saveProfile(displayName);
      onSaved();
      setMessage("Name saved.");
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setBusy("");
    }
  }

  async function saveKey() {
    if (!key.trim()) return;
    setBusy("key");
    setError("");
    setMessage("");
    try {
      await api.saveApiKey(key.trim());
      setKey("");
      setSettings(await api.getSettings());
      setMessage("Key validated and saved locally.");
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setBusy("");
    }
  }

  async function testKey() {
    setBusy("test");
    setError("");
    setMessage("");
    try {
      await api.testApiKey();
      setMessage("Gemini accepted the key.");
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setBusy("");
    }
  }

  async function clearKey() {
    setBusy("clear");
    setError("");
    setMessage("");
    try {
      await api.clearApiKey();
      setSettings(await api.getSettings());
      setMessage("Key removed.");
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setBusy("");
    }
  }

  async function findModels() {
    setBusy("models");
    setError("");
    setMessage("");
    try {
      const found = await api.listModels();
      setModels(found);
      if (!found.includes(model)) {
        const flash = found.find((item) => item.includes("flash")) ?? found[0];
        if (flash) setModel(flash);
      }
      setMessage(`${found.length} models available to this key. Pick one, then save.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setBusy("");
    }
  }

  async function saveModel() {
    setBusy("model");
    setError("");
    setMessage("");
    try {
      await api.saveModel(model);
      setMessage("Model saved.");
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : String(caught));
    } finally {
      setBusy("");
    }
  }

  return (
    <div className="min-h-screen">
      <header className="border-b border-line">
        <div className="container-page flex h-[62px] items-center justify-between gap-6">
          <button type="button" onClick={onBack} className="label inline-flex min-h-[36px] items-center hover:text-ink">
            ← The table
          </button>
          <span className="label">Settings</span>
        </div>
      </header>

      <main className="container-page max-w-[820px] py-10 md:py-14">
        <p className="label">The engine room</p>
        <h1 className="display mt-3 text-[46px] md:text-[54px]">Your local setup.</h1>
        <p className="mt-3 max-w-[56ch] text-[15px] leading-relaxed text-muted">
          The key stays in a private local file. The sessions stay in a SQLite file on this Mac.
        </p>

        {message ? (
          <p className="mt-6 border-l-2 border-agree bg-agree/5 px-4 py-3 text-[13.5px] text-agree">
            {message}
          </p>
        ) : null}
        {error ? (
          <p className="mt-6 border-l-2 border-dissent bg-dissent/5 px-4 py-3 text-[13.5px] text-dissent">
            {error}
          </p>
        ) : null}

        <section className="card mt-8 p-6">
          <h2 className="text-[15px] font-medium">You</h2>
          <div className="mt-5 flex flex-col gap-3 sm:flex-row">
            <input
              className="field"
              value={displayName}
              onChange={(event) => setDisplayName(event.target.value)}
              placeholder="Your name"
            />
            <button type="button" className="btn btn-quiet shrink-0" onClick={() => void saveName()} disabled={busy === "name"}>
              {busy === "name" ? "Saving…" : "Save name"}
            </button>
          </div>
        </section>

        <section className="card mt-5 p-6">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div>
              <h2 className="text-[15px] font-medium">Gemini</h2>
              <p className="mt-1 text-[13px] text-muted">
                One key, stored in a user-only file in the app data folder. Model can be changed independently.
              </p>
            </div>
            <span className={`label ${settings?.has_key ? "!text-agree" : "!text-dissent"}`}>
              {settings?.has_key ? "Key saved" : "No key"}
            </span>
          </div>

          <div className="mt-5 flex flex-col gap-3 sm:flex-row">
            <input
              className="field"
              type="password"
              value={key}
              onChange={(event) => setKey(event.target.value)}
              placeholder={settings?.has_key ? "•••••••• saved — paste a new key to replace" : "Paste a Gemini API key"}
              autoComplete="off"
            />
            <button type="button" className="btn btn-primary shrink-0" onClick={() => void saveKey()} disabled={busy === "key" || !key.trim()}>
              {busy === "key" ? "Testing…" : "Save key"}
            </button>
          </div>

          <div className="mt-4 flex flex-wrap items-center gap-4">
            <button type="button" className="label hover:text-ink" onClick={() => void testKey()} disabled={busy === "test"}>
              {busy === "test" ? "Testing…" : "Test connection"}
            </button>
            <button type="button" className="label hover:text-dissent" onClick={() => void clearKey()} disabled={busy === "clear"}>
              Remove key
            </button>
          </div>

          <div className="mt-6 border-t border-line pt-5">
            <label className="field-label" htmlFor="model">
              Model
            </label>
            <div className="flex flex-col gap-3 sm:flex-row">
              <input
                id="model"
                className="field font-mono text-[12.5px]"
                value={model}
                onChange={(event) => setModel(event.target.value)}
                placeholder="gemini-3.8-flash"
              />
              <button type="button" className="btn btn-quiet shrink-0" onClick={() => void findModels()} disabled={busy === "models"}>
                {busy === "models" ? "Finding…" : "Find models"}
              </button>
              <button type="button" className="btn btn-quiet shrink-0" onClick={() => void saveModel()} disabled={busy === "model"}>
                {busy === "model" ? "Saving…" : "Save model"}
              </button>
            </div>

            {models.length > 0 ? (
              <div className="mt-3">
                <label className="field-label" htmlFor="available-models">
                  Available models ({models.length})
                </label>
                <select
                  id="available-models"
                  className="field font-mono text-[12.5px]"
                  value={models.includes(model) ? model : ""}
                  onChange={(event) => {
                    if (event.target.value) setModel(event.target.value);
                  }}
                >
                  <option value="">Choose one of {models.length} models…</option>
                  {models.map((item) => (
                    <option key={item} value={item}>
                      {item}
                    </option>
                  ))}
                </select>
                <p className="mt-1.5 text-[11.5px] leading-relaxed text-muted">
                  All {models.length} models are listed here. The field above still accepts a custom id.
                </p>
              </div>
            ) : (
              <p className="mt-2 text-[11.5px] leading-relaxed text-muted">
                Model ids change. Use “Find models” to see what this API key can actually call.
              </p>
            )}
          </div>
        </section>

        <section className="card mt-5 p-6">
          <h2 className="text-[15px] font-medium">Data</h2>
          <p className="mt-2 break-all font-mono text-[11.5px] leading-relaxed text-muted">
            {settings?.data_dir ?? "…"}
          </p>
          <div className="mt-4 flex flex-wrap gap-3">
            <button type="button" className="btn btn-quiet" onClick={() => void api.openDataFolder()}>
              Open in Finder
            </button>
            <button type="button" className="btn btn-quiet" onClick={() => void api.quit()}>
              Quit Councils
            </button>
          </div>
          <p className="mt-4 text-[11.5px] leading-relaxed text-muted">
            Version {version}. No auto-update, no telemetry, no account.
          </p>
        </section>
      </main>
    </div>
  );
}
