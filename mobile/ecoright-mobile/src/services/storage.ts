import AsyncStorage from '@react-native-async-storage/async-storage';
import type { HistoryItem } from '../types';

const HISTORY_CACHE = 'ecoright.history.cache.v1';
const SESSION_KEY = 'ecoright.session.v1';
const SESSIONS_KEY = 'ecoright.sessions.v2';
const LEGACY_OWNER_KEY = 'ecoright.session.legacy-owner.v1';
const MAX_CACHED = 200;

export interface SessionScope {
  apiBase: string;
  sessionId: string;
}

export function normalizeApiBase(value: string): string {
  const url = new URL(value.trim());
  if (!['http:', 'https:'].includes(url.protocol) || /^https?:\/\/[^/]*@/i.test(url.href)) {
    throw new Error('Invalid API address');
  }
  return url.origin + url.pathname.replace(/\/+$/, '');
}

export function newSessionId(): string {
  return globalThis.crypto?.randomUUID?.()
    || `sess-${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}-${Math.random().toString(36).slice(2)}`;
}

let sessionWrites = Promise.resolve();

export function persistApiSessions(sessions: Record<string, string>): Promise<void> {
  const raw = JSON.stringify(sessions);
  sessionWrites = sessionWrites.then(() => AsyncStorage.setItem(SESSIONS_KEY, raw)).catch(() => {});
  return sessionWrites;
}

export async function loadApiSessions(currentBase: string): Promise<Record<string, string>> {
  const base = normalizeApiBase(currentBase);
  const sessions: Record<string, string> = Object.create(null);
  try {
    const raw = await AsyncStorage.getItem(SESSIONS_KEY);
    const parsed = JSON.parse(raw || '{}');
    if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
      for (const [key, value] of Object.entries(parsed)) {
        if (typeof value === 'string' && value && normalizeApiBase(key) === key) sessions[key] = value;
      }
    }
    const legacy = await AsyncStorage.getItem(SESSION_KEY);
    const owner = await AsyncStorage.getItem(LEGACY_OWNER_KEY);
    if (legacy && !owner) await AsyncStorage.setItem(LEGACY_OWNER_KEY, base);
    if (!sessions[base] && legacy && (!owner || owner === base)) {
      // Persist the claim first. Even if cleanup fails, another API cannot adopt it.
      await AsyncStorage.setItem(LEGACY_OWNER_KEY, base);
      sessions[base] = legacy;
    }
    if (!sessions[base]) sessions[base] = newSessionId();
    await persistApiSessions(sessions);
    await AsyncStorage.removeItem(SESSION_KEY);
    // Global history has no trustworthy API identity; never migrate its records.
    await AsyncStorage.removeItem(HISTORY_CACHE);
  } catch {
    // A failed claim never adopts the old ID; use an isolated in-memory session.
  }
  if (!sessions[base]) sessions[base] = newSessionId();
  return sessions;
}

function historyCacheKey(scope: SessionScope): string {
  return `ecoright.history.cache.v2:${encodeURIComponent(normalizeApiBase(scope.apiBase))}:${scope.sessionId}`;
}

export async function cacheHistory(scope: SessionScope, items: HistoryItem[]): Promise<void> {
  try {
    await AsyncStorage.setItem(historyCacheKey(scope), JSON.stringify(items.slice(0, MAX_CACHED)));
  } catch {
    // Cache is best-effort. The explicit scope is captured before any await.
  }
}

export async function loadCachedHistory(scope: SessionScope): Promise<HistoryItem[]> {
  try {
    const raw = await AsyncStorage.getItem(historyCacheKey(scope));
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as HistoryItem[]) : [];
  } catch {
    return [];
  }
}

export async function clearCachedHistory(scope: SessionScope): Promise<void> {
  try {
    await AsyncStorage.removeItem(historyCacheKey(scope));
  } catch {
    // Ignore.
  }
}
