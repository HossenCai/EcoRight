import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { useColorScheme } from 'react-native';
import AsyncStorage from '@react-native-async-storage/async-storage';
import { makeTheme, Theme, ThemeMode } from '../theme';
import { API_OVERRIDE_ALLOWED, configureApi, detectApiBase, getApiScope, logEvent, type ApiScope } from '../services/api';
import { loadApiSessions, newSessionId, normalizeApiBase, persistApiSessions } from '../services/storage';
import type { AppSettings, Lang } from '../types';

const SETTINGS_KEY = 'ecoright.settings.v2';

const defaultSettings: AppSettings = {
  // Auto-detected from the Metro host: the LAN IP on a physical device,
  // localhost in the simulator. Never hardcode a dev machine IP here.
  apiBase: detectApiBase(),
  apiBaseAuto: true,
  lang: 'en',
  themeMode: 'system',
  // Training consent is opt-in. The first-run prompt records the answer and
  // nothing is kept for training until the user explicitly allows it.
  consent: false,
  consentDecided: false,
};

interface AppContextValue {
  settings: AppSettings;
  sessionId: string;
  apiScope: ApiScope;
  hydrated: boolean;
  theme: Theme;
  isDark: boolean;
  updateSettings: (patch: Partial<AppSettings>) => void;
  setLang: (lang: Lang) => void;
  setThemeMode: (mode: ThemeMode) => void;
  setConsent: (consent: boolean) => void;
  decideConsent: (consent: boolean) => void;
  setApiBase: (apiBase: string) => void;
  useDetectedApiBase: () => void;
}

const AppContext = createContext<AppContextValue | null>(null);

export function AppProvider({ children }: { children: React.ReactNode }) {
  const systemScheme = useColorScheme();
  const [app, setApp] = useState(() => ({
    settings: defaultSettings, sessionId: '', apiScope: getApiScope(), hydrated: false,
  }));
  const { settings, sessionId, apiScope, hydrated } = app;
  const current = useRef(app);
  const sessions = useRef<Record<string, string>>(Object.create(null));
  const settingsWrites = useRef(Promise.resolve());

  // Update API configuration and the matching React state together, before any
  // child focus effect can issue a request with the previous session.
  const applySettings = useCallback((next: AppSettings) => {
    const base = normalizeApiBase(next.apiBase);
    next = { ...next, apiBase: base };
    const id = sessions.current[base] || (sessions.current[base] = newSessionId());
    configureApi({ apiBase: base, sessionId: id, consent: next.consent, lang: next.lang });
    const value = { settings: next, sessionId: id, apiScope: getApiScope(), hydrated: true };
    current.current = value;
    setApp(value);
    persistApiSessions(sessions.current);
  }, []);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      let merged = { ...defaultSettings };
      try {
        const raw = await AsyncStorage.getItem(SETTINGS_KEY);
        if (raw) merged = { ...merged, ...JSON.parse(raw) };
      } catch { /* Keep defaults when settings cannot be read. */ }
      if (merged.apiBaseAuto !== false || !API_OVERRIDE_ALLOWED) {
        merged.apiBase = detectApiBase();
        merged.apiBaseAuto = true;
      }
      try { merged.apiBase = normalizeApiBase(merged.apiBase); }
      catch { merged.apiBase = normalizeApiBase(detectApiBase()); }
      const stored = await loadApiSessions(merged.apiBase);
      if (cancelled) return;
      sessions.current = stored;
      applySettings(merged);
    })();
    return () => { cancelled = true; };
  }, [applySettings]);

  const updateSettings = useCallback((patch: Partial<AppSettings>) => {
    if (!current.current.hydrated) return;
    const next = { ...current.current.settings, ...patch };
    // Even callers of updateSettings cannot bypass the release endpoint policy.
    if (!API_OVERRIDE_ALLOWED) {
      next.apiBase = detectApiBase();
      next.apiBaseAuto = true;
    }
    try { next.apiBase = normalizeApiBase(next.apiBase); }
    catch { return; }
    applySettings(next);
    const raw = JSON.stringify(next);
    settingsWrites.current = settingsWrites.current
      .then(() => AsyncStorage.setItem(SETTINGS_KEY, raw)).catch(() => {});
  }, [applySettings]);

  const setLang = useCallback((lang: Lang) => updateSettings({ lang }), [updateSettings]);
  const setThemeMode = useCallback((themeMode: ThemeMode) => updateSettings({ themeMode }), [updateSettings]);
  const setConsent = useCallback(
    (consent: boolean) => updateSettings({ consent, consentDecided: true }),
    [updateSettings],
  );
  const decideConsent = useCallback(
    (consent: boolean) => updateSettings({ consent, consentDecided: true }),
    [updateSettings],
  );
  const setApiBase = useCallback(
    (apiBase: string) => {
      if (!API_OVERRIDE_ALLOWED) return;
      updateSettings({ apiBase, apiBaseAuto: false });
    },
    [updateSettings],
  );
  const useDetectedApiBase = useCallback(
    () => updateSettings({ apiBase: detectApiBase(), apiBaseAuto: true }),
    [updateSettings],
  );

  const isDark = settings.themeMode === 'system'
    ? systemScheme === 'dark'
    : settings.themeMode === 'dark';

  const theme = useMemo(() => makeTheme(isDark), [isDark]);

  // One page view per launch, after hydration has configured the API.
  const launched = useRef(false);
  useEffect(() => {
    if (!hydrated || !sessionId || launched.current) return;
    launched.current = true;
    logEvent('pageview');
  }, [hydrated, sessionId]);

  const value = useMemo<AppContextValue>(() => ({
    settings,
    sessionId,
    apiScope,
    hydrated,
    theme,
    isDark,
    updateSettings,
    setLang,
    setThemeMode,
    setConsent,
    decideConsent,
    setApiBase,
    useDetectedApiBase,
  }), [settings, sessionId, apiScope, hydrated, theme, isDark, updateSettings, setLang, setThemeMode, setConsent, decideConsent, setApiBase, useDetectedApiBase]);

  // Reset navigation (including Result/HistoryDetail route params), local scan
  // state and history on a real API switch; never reset the consent settings.
  return <AppContext.Provider value={value}>
    <React.Fragment key={apiScope.generation}>{children}</React.Fragment>
  </AppContext.Provider>;
}

export function useApp(): AppContextValue {
  const value = useContext(AppContext);
  if (!value) throw new Error('useApp must be used inside AppProvider');
  return value;
}
