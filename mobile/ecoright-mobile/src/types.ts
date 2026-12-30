export interface ClassificationResult {
  item: string;
  item_zh: string;
  item_ms?: string | null;
  item_ta?: string | null;
  category: string;
  category_zh: string;
  category_ms?: string | null;
  category_ta?: string | null;
  bin: string;
  bin_color: string;
  reason: string;
  reason_zh: string;
  reason_ms?: string | null;
  reason_ta?: string | null;
  instructions?: string | null;
  instructions_zh?: string | null;
  instructions_ms?: string | null;
  instructions_ta?: string | null;
  confidence: number;
}

export interface ClassifyResponse {
  success: boolean;
  file_id: string;
  file_url: string;
  results: ClassificationResult[];
  processing_time_ms: number;
  message: string;
  record_id?: string;
  session_id?: string;
}

export interface HistoryItem {
  file_id: string;
  file_url: string;
  uploaded_at: string;
  original_filename: string;
  file_size: number;
  record_id?: string;
  session_id?: string;
  text_query?: string;
  category?: string;
  results: ClassificationResult[];
}

export interface FeedbackPayload {
  record_id: string;
  rating?: 'up' | 'down';
  corrected_item?: string;
  corrected_category?: string;
  corrected_bin?: string;
  comment?: string;
  meta?: Record<string, unknown>;
}

export interface ConversationTurnInput {
  role: 'user' | 'assistant';
  content: string;
  record_id?: string;
}

/** A locally picked image, before it is compressed for upload. */
export interface PickedImage {
  uri: string;
  fileName?: string | null;
  mimeType?: string | null;
}

export interface SystemInfo {
  name: string;
  version: string;
  uptime_seconds: number;
  llm_provider: string;
  llm_model: string;
  rules_count: number;
  data_dir: string;
  admin_auth_enabled: boolean;
  dataset_schema_version: string;
}

export type Lang = 'en' | 'zh' | 'ms' | 'ta';
export type ThemeMode = 'system' | 'light' | 'dark';

export interface AppSettings {
  apiBase: string;
  /** True while `apiBase` follows the Metro host instead of a manual override. */
  apiBaseAuto: boolean;
  lang: Lang;
  themeMode: ThemeMode;
  /** Whether the uploader allows keeping scans for model training. */
  consent: boolean;
  /**
   * Whether the user has answered the first-run consent prompt. Kept separate
   * from `consent` so a decline is remembered and the prompt is not shown
   * again on every launch.
   */
  consentDecided: boolean;
}
