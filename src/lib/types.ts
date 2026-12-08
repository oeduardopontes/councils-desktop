export type Accent = "cobalt" | "moss" | "clay" | "brass" | "plum" | "slate";

export interface Voice {
  tone: string;
  rhythm: string;
  vocabulary: string[];
  moves: string[];
}

export interface Worldview {
  beliefs: string[];
  heuristics: string[];
  avoids: string[];
}

export interface Position {
  claim: string;
  stance: string;
  source_ids: string[];
}

export interface Quote {
  text: string;
  source: string;
}

export interface Persona {
  id: string;
  name: string;
  headline: string;
  role: string;
  org: string;
  accent: Accent;
  summary: string;
  one_liner: string;
  domains: string[];
  voice: Voice;
  worldview: Worldview;
  positions: Position[];
  quotes: Quote[];
  blind_spots: string[];
  style: string;
  is_default: boolean;
}

export interface Council {
  id: string;
  name: string;
  description: string;
  personas: Persona[];
}

export interface Profile {
  name: string;
}

export interface SessionSummary {
  id: string;
  title: string;
  created_at: string;
  updated_at: string;
  turns: number;
}

export interface Disagreement {
  issue: string;
  between: string[];
  positions: string;
}

export interface Synthesis {
  consensus: string[];
  disagreements: Disagreement[];
  movements: string[];
  sharpest_objection: string;
  recommendation: string;
  next_actions: string[];
  open_questions: string[];
  confidence: "low" | "medium" | "high" | string;
}

export interface Reply {
  persona_id: string;
  content: string;
}

export interface Turn {
  id: string;
  index_no: number;
  question: string;
  context: string;
  synthesis: Synthesis | null;
  replies: Reply[];
  rebuttals: Reply[];
  created_at: string;
}

export interface SessionDetail {
  id: string;
  title: string;
  created_at: string;
  updated_at: string;
  turns: Turn[];
}

export interface Bootstrap {
  profile: Profile | null;
  personas: Persona[];
  council: Council | null;
  sessions: SessionSummary[];
  has_key: boolean;
  model: string;
  mock: boolean;
  version: string;
}

export interface SettingsView {
  model: string;
  data_dir: string;
  has_key: boolean;
  mock: boolean;
}

export interface CreatedTurn {
  session_id: string;
  turn_id: string;
}

export type CouncilEvent =
  | { type: "start"; turnId: string; personas: Array<{ id: string; name: string }> }
  | { type: "persona_start"; turnId: string; personaId: string }
  | { type: "persona_delta"; turnId: string; personaId: string; text: string }
  | { type: "persona_done"; turnId: string; personaId: string }
  | { type: "persona_error"; turnId: string; personaId: string; message: string }
  | { type: "rebuttal_start"; turnId: string; personaIds: string[] }
  | { type: "rebuttal_persona_start"; turnId: string; personaId: string }
  | { type: "rebuttal_delta"; turnId: string; personaId: string; text: string }
  | { type: "rebuttal_done"; turnId: string; personaId: string }
  | { type: "rebuttal_error"; turnId: string; personaId: string; message: string }
  | { type: "synthesis_start"; turnId: string }
  | { type: "done"; turnId: string; synthesis: Synthesis }
  | { type: "synthesis_error"; turnId: string; message: string };
