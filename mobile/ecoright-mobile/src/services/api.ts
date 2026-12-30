import { Platform } from 'react-native';
import Constants from 'expo-constants';
import { fetch as expoFetch } from 'expo/fetch';
import { File as FsFile } from 'expo-file-system';
import type {
  ClassifyResponse,
  ConversationTurnInput,
  FeedbackPayload,
  HistoryItem,
  Lang,
  PickedImage,
} from '../types';
import { prepareImageForUpload } from './image';
import { normalizeApiBase, type SessionScope } from './storage';
import { APP_VERSION } from '../version';

export type { PickedImage } from '../types';

/**
 * Client-facing API paths. Keep in sync with the route table in
 * `crates/ecoright-api/src/handlers/`.
 */
const API = {
  health: '/health',
  classify: '/api/classify',
  history: '/api/history',
  feedback: '/api/feedback',
  conversation: '/api/conversation',
  events: '/api/events',
} as const;

/** `GET /api/history` clamps `limit` to this value server-side. */
export const MAX_HISTORY_LIMIT = 200;

interface ApiConfig {
  apiBase: string;
  sessionId: string;
  consent: boolean;
  lang: Lang;
}

/**
 * Whether the user may type a server address in Settings.
 *
 * Release builds bake the endpoint in at build time (`EXPO_PUBLIC_API_BASE`,
 * see `eas.json` / `mobile/ecoright-mobile/.env`), so end users never need to
 * know — or change — it. The editable field stays available in development
 * builds, or when a build explicitly opts in with
 * `EXPO_PUBLIC_ALLOW_API_OVERRIDE=1` (e.g. an internal QA build).
 */
export const API_OVERRIDE_ALLOWED =
  __DEV__ || process.env.EXPO_PUBLIC_ALLOW_API_OVERRIDE === '1';

function normalizeBase(value: string): string {
  return normalizeApiBase(value);
}

/** Host portion of Expo's `hostUri` (`192.168.1.10:8081`, `[::1]:8081`, …). */
function metroHost(): string | undefined {
  const hostUri = Constants.expoConfig?.hostUri;
  if (!hostUri) return undefined;
  const authority = hostUri.includes('://') ? hostUri.split('://')[1] : hostUri;
  const host = authority.split('/')[0];
  if (host.startsWith('[')) {
    const end = host.indexOf(']');
    return end > 0 ? host.slice(1, end) : host;
  }
  return host.split(':')[0];
}

/**
 * Pick the API host for the current runtime:
 * - `EXPO_PUBLIC_API_BASE` wins when provided at build/start time. This is how
 *   release builds are pointed at the deployed server.
 * - In Expo Go / dev builds, reuse the Metro host (LAN IP on a real device,
 *   localhost in the simulator) and assume the API runs on port 3006.
 * - Android emulators reach the host machine through `10.0.2.2`, not
 *   `localhost`.
 * - A release build without the variable is a build-time mistake; it falls
 *   back to localhost so the failure is obvious rather than silent.
 */
export function detectApiBase(): string {
  const envBase = process.env.EXPO_PUBLIC_API_BASE;
  if (envBase) return normalizeBase(envBase);

  if (__DEV__) {
    const host = metroHost();
    if (host && host !== 'localhost' && host !== '127.0.0.1' && host !== '::1') {
      const authority = host.includes(':') ? `[${host}]` : host;
      return `http://${authority}:3006`;
    }
    if (Platform.OS === 'android') {
      return 'http://10.0.2.2:3006';
    }
  }
  return 'http://localhost:3006';
}

let config: ApiConfig = {
  apiBase: detectApiBase(),
  sessionId: '',
  // Opt-in: the app must never assume the uploader allows training use.
  consent: false,
  lang: 'en',
};

export interface ApiScope extends SessionScope {
  generation: number;
}

let scope: ApiScope = { apiBase: config.apiBase, sessionId: config.sessionId, generation: 0 };

export function getApiScope(): ApiScope {
  return scope;
}

export function isApiScopeCurrent(candidate: ApiScope): boolean {
  return candidate === scope;
}

function assertCurrentScope(candidate: ApiScope): void {
  if (!isApiScopeCurrent(candidate)) throw new Error('API instance changed');
}

export function configureApi(patch: Partial<ApiConfig>) {
  const next = { ...config, ...patch };
  next.apiBase = normalizeBase(next.apiBase);
  if (next.apiBase !== config.apiBase || next.sessionId !== config.sessionId) {
    scope = { apiBase: next.apiBase, sessionId: next.sessionId, generation: scope.generation + 1 };
  }
  config = next;
}

export function getApiBase(): string {
  return config.apiBase;
}

export function absoluteUrl(path: string | undefined): string {
  if (!path) return '';
  if (/^https?:\/\//i.test(path)) return path;
  return `${config.apiBase}${path.startsWith('/') ? path : `/${path}`}`;
}

export function clientPlatform(): string {
  if (Platform.OS === 'ios') return 'ios';
  if (Platform.OS === 'android') return 'android';
  return 'web';
}

function headers(extra: Record<string, string> = {}, client: ApiConfig = config): Record<string, string> {
  return {
    'X-Session-Id': client.sessionId,
    'X-Platform': clientPlatform(),
    'X-App-Version': APP_VERSION,
    'X-Training-Consent': client.consent ? 'true' : 'false',
    ...extra,
  };
}

export class ApiError extends Error {
  status: number;
  /** Machine-readable `error_code` from the API, when it sent one. */
  code?: string;

  constructor(message: string, status: number, code?: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

async function request(path: string, options: RequestInit = {}, timeoutMs = 60000): Promise<Response> {
  const started = getApiScope();
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);

  try {
    const response = await fetch(`${config.apiBase}${path}`, {
      ...options,
      signal: controller.signal,
      headers: headers((options.headers as Record<string, string>) || {}),
    });

    if (!response.ok) {
      let message = `HTTP ${response.status}`;
      let code: string | undefined;
      try {
        const data = await response.json();
        message = data.error || data.message || message;
        code = data.error_code || undefined;
      } catch {
        // Non-JSON error body.
      }
      throw new ApiError(message, response.status, code);
    }

    assertCurrentScope(started);
    return response;
  } finally {
    clearTimeout(timer);
  }
}

export async function classifyImage(
  image: PickedImage,
  question?: string,
): Promise<ClassifyResponse> {
  const started = getApiScope();
  const client = { ...config };
  // Capture before image preparation, which may finish after an API switch.
  const prepared = await prepareImageForUpload(image);
  assertCurrentScope(started);
  const name = prepared.fileName || `photo-${Date.now()}.jpg`;

  // React Native 0.88's FormData rejects the legacy `{ uri, name, type }` part
  // ("Unsupported FormDataPart implementation"), so the picked file is wrapped
  // in a real Blob via expo-file-system and uploaded with expo/fetch, which
  // streams multipart bodies natively.
  const file = new FsFile(prepared.uri);
  // The picked file can disappear between the first scan and a follow-up (iOS
  // purges the picker cache, or the manipulation step fell back to a URI the
  // file API cannot read). Sending an empty part used to surface as the
  // provider rejecting the image, which reads as "server cannot process this
  // image"; fail early with a message the user can act on.
  try {
    if (!file.exists || file.size === 0) {
      throw new ApiError('The selected image is no longer available', 0, 'IMAGE_UNAVAILABLE');
    }
  } catch (error) {
    if (error instanceof ApiError) throw error;
    // Older runtimes may not expose `exists`/`size`; let the upload decide.
  }

  const form = new FormData();
  form.append('image', file as unknown as Blob, name);
  if (question && question.trim()) form.append('text', question.trim());
  form.append('session_id', client.sessionId);
  form.append('platform', clientPlatform());
  form.append('app_version', APP_VERSION);
  form.append('consent', client.consent ? 'true' : 'false');

  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 90000);

  try {
    const response = await expoFetch(`${client.apiBase}${API.classify}?lang=${client.lang}`, {
      method: 'POST',
      body: form,
      headers: headers({}, client),
      signal: controller.signal,
    });

    if (!response.ok) {
      let message = `HTTP ${response.status}`;
      let code: string | undefined;
      try {
        const data = await response.json();
        message = data.error || data.message || message;
        code = data.error_code || undefined;
      } catch {
        // Non-JSON error body.
      }
      throw new ApiError(message, response.status, code);
    }

    const data = (await response.json()) as ClassifyResponse;
    assertCurrentScope(started);
    if (!data.success) throw new ApiError(data.message || 'Classification failed', 200);
    return data;
  } finally {
    clearTimeout(timer);
  }
}

export async function getHistory(limit = MAX_HISTORY_LIMIT): Promise<HistoryItem[]> {
  const started = getApiScope();
  const bounded = Math.min(Math.max(1, Math.trunc(limit)), MAX_HISTORY_LIMIT);
  const response = await request(`${API.history}?limit=${bounded}`);
  const data = await response.json();
  assertCurrentScope(started);
  return (data.items || []) as HistoryItem[];
}

export async function deleteHistory(fileId: string): Promise<void> {
  await request(`${API.history}/${encodeURIComponent(fileId)}`, { method: 'DELETE' });
}

export async function clearServerHistory(): Promise<number> {
  const response = await request(API.history, { method: 'DELETE' });
  const data = await response.json();
  return Number(data.deleted) || 0;
}

export async function sendFeedback(payload: FeedbackPayload): Promise<void> {
  await request(API.feedback, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      session_id: config.sessionId,
      ...payload,
    }),
  });
}

export async function logConversation(
  recordId: string | undefined,
  question: string,
  answerSummary: string,
): Promise<void> {
  const turns: ConversationTurnInput[] = [];
  if (question.trim()) {
    turns.push({ role: 'user', content: question.trim(), record_id: recordId });
  }
  if (answerSummary.trim()) {
    turns.push({ role: 'assistant', content: answerSummary.trim(), record_id: recordId });
  }

  await Promise.all(turns.map((turn) => request(API.conversation, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      session_id: config.sessionId,
      record_id: turn.record_id,
      role: turn.role,
      content: turn.content,
      language: config.lang,
      platform: clientPlatform(),
    }),
  }).catch(() => undefined)));
}

/**
 * First-party usage stats. Fire-and-forget: a failed beacon must never surface
 * to the user or delay the action they asked for. No third-party SDK, no
 * advertising identifier — the same anonymous session id the API already sees.
 */
export function logEvent(kind: 'pageview' | 'event', name?: string): void {
  request(API.events, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      kind,
      name,
      lang: config.lang,
      platform: clientPlatform(),
      app_version: APP_VERSION,
      session_id: config.sessionId,
    }),
  }, 5000).catch(() => undefined);
}

export async function healthCheck(base?: string): Promise<boolean> {
  try {
    const target = normalizeBase(base || config.apiBase);
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 6000);
    const response = await fetch(`${target}${API.health}`, { signal: controller.signal });
    clearTimeout(timer);
    return response.ok;
  } catch {
    return false;
  }
}
