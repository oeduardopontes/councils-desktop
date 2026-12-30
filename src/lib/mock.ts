import ada from "../../src-tauri/personas/ada-lovelace.md?raw";
import marcus from "../../src-tauri/personas/marcus-aurelius.md?raw";
import machiavelli from "../../src-tauri/personas/niccolo-machiavelli.md?raw";
import type {
  Bootstrap,
  Council,
  CouncilEvent,
  CreatedTurn,
  Persona,
  Profile,
  SessionDetail,
  SessionSummary,
  SettingsView,
  Synthesis,
  Turn,
} from "./types";

// Design work only. The app reads and checks these files in Rust.
const personas = [marcus, ada, machiavelli].map((file) => {
  const lines = file.split("---")[1].trim().split("\n");
  return Object.fromEntries(lines.map((line) => line.split(/:\s*(.*)/))) as unknown as Persona;
});
const council: Council = {
  id: "c-long-view",
  name: "The Long View",
  description: "Three older voices for decisions that keep you up at night.",
  personas,
};

let profile: Profile | null = null;
const sessions = new Map<string, SessionDetail>();
let model = "gemini-3.8-flash";
let handler: ((event: CouncilEvent) => void) | null = null;

function uid(): string {
  return crypto.randomUUID();
}

function sessionSummary(session: SessionDetail): SessionSummary {
  return {
    id: session.id,
    title: session.title,
    created_at: session.created_at,
    updated_at: session.updated_at,
    turns: session.turns.length,
  };
}

function title(question: string): string {
  const clean = question.replace(/\s+/g, " ").trim();
  if (clean.length <= 78) return clean;
  return `${clean.slice(0, 75).replace(/\s+\S*$/, "")}…`;
}

function emit(event: CouncilEvent) {
  handler?.(event);
}

function wait(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function replyFor(persona: Persona): string {
  return `${persona.one_liner}\n\nI would start by refusing the way the question is framed.\n\nName the next reversible step, then take it.\n\nPut a date on it before you put a story on it.`;
}

function rebuttalFor(persona: Persona, other: Persona): string {
  return `I will take ${other.name}'s point. It changes the order of my answer, not its direction.\n\n${persona.one_liner} The condition I would add is this: name the next reversible step. If that is not true, the recommendation should change.`;
}

const synthesis: Synthesis = {
  consensus: [
    "The decision should be made against a test and a date, not against a mood.",
    "The apparently safe option carries a cost that has not been named yet.",
    "More information is available cheaply; the council disagrees on how much is enough.",
  ],
  disagreements: [
    {
      issue: "Whether to act on judgment or wait for proof.",
      between: ["Marcus Aurelius", "Ada Lovelace"],
      positions:
        "Marcus is willing to move once the judgment is clear. Ada wants a specified experiment first, with a measurable result.",
    },
    {
      issue: "How much weight to give other people's commitments.",
      between: ["Ada Lovelace", "Niccolò Machiavelli"],
      positions:
        "Ada treats a model as the evidence. Machiavelli treats signed commitments and leverage as the only evidence that counts.",
    },
  ],
  movements: [
    "Marcus moved toward a hard deadline, but insisted the experiment must be one you would choose without an audience.",
    "Ada narrowed the test to one paying client and one month of revenue.",
    "Machiavelli hardened on leverage: the buffer is for creating a choice, not for proving courage.",
  ],
  sharpest_objection:
    "The option you are calling safe has a cost you have not priced: it consumes the exact time and attention the other path needs.",
  recommendation:
    "Do not decide this as a binary. Define what a ninety-day experiment would have to produce, then run it before you commit either way. If the experiment produces the number, choose the harder path. If it does not, take the safer one with a review date attached — and stop treating the decision as a verdict on your character.",
  next_actions: [
    "Write the decision down in one sentence, with a deadline.",
    "Name the evidence that would change your mind.",
    "Run the cheapest experiment that produces that evidence.",
    "Tell one person who will ask you about it on the date.",
  ],
  open_questions: [
    "Is the safer option genuinely safer, or just more familiar?",
    "What would you have to admit to yourself if the experiment failed?",
  ],
  confidence: "medium",
};

async function runTurn(sessionId: string, turnId: string) {
  const session = sessions.get(sessionId);
  const turn = session?.turns.find((item) => item.id === turnId);
  if (!session || !turn) return;

  emit({
    type: "start",
    turnId,
    personas: council.personas.map((persona) => ({ id: persona.id, name: persona.name })),
  });

  for (const persona of council.personas) {
    emit({ type: "persona_start", turnId, personaId: persona.id });
    const text = replyFor(persona);
    for (const word of text.split(/(\s+)/)) {
      turn.replies.find((reply) => reply.persona_id === persona.id)!.content += word;
      emit({ type: "persona_delta", turnId, personaId: persona.id, text: word });
      await wait(8);
    }
    emit({ type: "persona_done", turnId, personaId: persona.id });
  }

  emit({
    type: "rebuttal_start",
    turnId,
    personaIds: council.personas.map((persona) => persona.id),
  });
  for (const [index, persona] of council.personas.entries()) {
    const other = council.personas[(index + 1) % council.personas.length];
    emit({ type: "rebuttal_persona_start", turnId, personaId: persona.id });
    const text = rebuttalFor(persona, other);
    turn.rebuttals.push({ persona_id: persona.id, content: "" });
    for (const word of text.split(/(\s+)/)) {
      turn.rebuttals.find((reply) => reply.persona_id === persona.id)!.content += word;
      emit({ type: "rebuttal_delta", turnId, personaId: persona.id, text: word });
      await wait(8);
    }
    emit({ type: "rebuttal_done", turnId, personaId: persona.id });
  }

  emit({ type: "synthesis_start", turnId });
  await wait(250);
  turn.synthesis = synthesis;
  emit({ type: "done", turnId, synthesis });
}

export const mock = {
  bootstrap(): Bootstrap {
    return {
      profile,
      personas,
      council,
      sessions: [...sessions.values()].map(sessionSummary),
      has_key: Boolean(profile),
      model,
      mock: true,
      version: "0.1.0",
      persona_problems: [],
    };
  },

  saveProfile(name: string): Profile {
    profile = { name };
    return profile;
  },

  saveApiKey(_key: string): void {
    profile ??= { name: "You" };
  },

  testApiKey(): void {},

  listModels(): string[] {
    return [model, "gemini-3.8-flash", "gemini-3.5-flash"];
  },

  clearApiKey(): void {
    profile = null;
  },

  createSession(question: string, context: string): CreatedTurn {
    const id = uid();
    const turnId = uid();
    const now = new Date().toISOString();
    const turn: Turn = {
      id: turnId,
      index_no: 0,
      question,
      context,
      synthesis: null,
      replies: council.personas.map((persona) => ({ persona_id: persona.id, content: "" })),
      rebuttals: [],
      created_at: now,
    };
    sessions.set(id, {
      id,
      title: title(question),
      created_at: now,
      updated_at: now,
      turns: [turn],
    });
    return { session_id: id, turn_id: turnId };
  },

  createTurn(sessionId: string, question: string, context: string): string {
    const session = sessions.get(sessionId);
    if (!session) throw new Error("That session no longer exists.");
    const turnId = uid();
    session.turns.push({
      id: turnId,
      index_no: session.turns.length,
      question,
      context,
      synthesis: null,
      replies: council.personas.map((persona) => ({ persona_id: persona.id, content: "" })),
      rebuttals: [],
      created_at: new Date().toISOString(),
    });
    session.updated_at = new Date().toISOString();
    return turnId;
  },

  runTurn(turnId: string): void {
    const session = [...sessions.values()].find((item) => item.turns.some((turn) => turn.id === turnId));
    if (!session) throw new Error("That round no longer exists.");
    void runTurn(session.id, turnId);
  },

  cancelTurn(): void {},

  getSession(sessionId: string): SessionDetail | null {
    return sessions.get(sessionId) ?? null;
  },

  listSessions(): SessionSummary[] {
    return [...sessions.values()].map(sessionSummary);
  },

  getPersonas(): Persona[] {
    return personas;
  },

  getSettings(): SettingsView {
    return {
      model,
      data_dir: "~/Library/Application Support/com.councils.desktop",
      has_key: Boolean(profile),
      mock: true,
    };
  },

  saveModel(next: string): void {
    model = next;
  },

  onEvent(next: (event: CouncilEvent) => void): () => void {
    handler = next;
    return () => {
      if (handler === next) handler = null;
    };
  },
};
