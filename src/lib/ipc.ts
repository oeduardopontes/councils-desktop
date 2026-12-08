import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  Bootstrap,
  CouncilEvent,
  CreatedTurn,
  Persona,
  Profile,
  SessionDetail,
  SessionSummary,
  SettingsView,
} from "./types";
import { mock } from "./mock";

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const useMock = import.meta.env.DEV && !inTauri;

export const api = {
  bootstrap: (): Promise<Bootstrap> =>
    useMock ? Promise.resolve(mock.bootstrap()) : invoke<Bootstrap>("bootstrap"),

  saveProfile: (name: string): Promise<Profile> =>
    useMock ? Promise.resolve(mock.saveProfile(name)) : invoke<Profile>("save_profile", { name }),

  saveApiKey: (key: string): Promise<void> =>
    useMock ? Promise.resolve(mock.saveApiKey(key)) : invoke<void>("save_api_key", { key }),

  testApiKey: (): Promise<void> =>
    useMock ? Promise.resolve(mock.testApiKey()) : invoke<void>("test_api_key"),

  listModels: (): Promise<string[]> =>
    useMock ? Promise.resolve(mock.listModels()) : invoke<string[]>("list_gemini_models"),

  clearApiKey: (): Promise<void> =>
    useMock ? Promise.resolve(mock.clearApiKey()) : invoke<void>("clear_api_key"),

  createSession: (question: string, context: string): Promise<CreatedTurn> =>
    useMock
      ? Promise.resolve(mock.createSession(question, context))
      : invoke<CreatedTurn>("create_session", { question, context }),

  createTurn: (sessionId: string, question: string, context: string): Promise<string> =>
    useMock
      ? Promise.resolve(mock.createTurn(sessionId, question, context))
      : invoke<string>("create_turn", { sessionId, question, context }),

  runTurn: (turnId: string): Promise<void> =>
    useMock ? Promise.resolve(mock.runTurn(turnId)) : invoke<void>("run_turn", { turnId }),

  cancelTurn: (turnId: string): Promise<void> =>
    useMock ? Promise.resolve(mock.cancelTurn()) : invoke<void>("cancel_turn", { turnId }),

  getSession: (sessionId: string): Promise<SessionDetail | null> =>
    useMock
      ? Promise.resolve(mock.getSession(sessionId))
      : invoke<SessionDetail | null>("get_session", { sessionId }),

  listSessions: (limit = 20): Promise<SessionSummary[]> =>
    useMock ? Promise.resolve(mock.listSessions()) : invoke<SessionSummary[]>("list_sessions", { limit }),

  getPersonas: (): Promise<Persona[]> =>
    useMock ? Promise.resolve(mock.getPersonas()) : invoke<Persona[]>("get_personas"),

  getSettings: (): Promise<SettingsView> =>
    useMock ? Promise.resolve(mock.getSettings()) : invoke<SettingsView>("get_settings"),

  saveModel: (model: string): Promise<void> =>
    useMock ? Promise.resolve(mock.saveModel(model)) : invoke<void>("save_model", { model }),

  openDataFolder: (): Promise<void> =>
    useMock ? Promise.resolve() : invoke<void>("open_data_folder"),

  openExternal: (url: string): Promise<void> =>
    useMock ? Promise.resolve() : invoke<void>("open_external", { url }),

  quit: (): Promise<void> => (useMock ? Promise.resolve() : invoke<void>("quit")),
};

export function onCouncilEvent(handler: (event: CouncilEvent) => void): Promise<UnlistenFn> {
  if (useMock) {
    return Promise.resolve(mock.onEvent(handler));
  }
  return listen<CouncilEvent>("council://event", (event) => handler(event.payload));
}
