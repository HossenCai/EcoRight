import { useEffect, useState } from 'react';
import {
  Alert,
  Linking,
  Platform,
  ScrollView,
  StyleSheet,
  Switch,
  Text,
  View,
} from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import Ionicons from '@expo/vector-icons/Ionicons';
import { APP_VERSION } from '../version';
import { useApp } from '../state/AppProvider';
import { useT } from '../i18n';
import { space } from '../theme';
import { Card, GhostButton, Screen, SectionHeader, Segmented, TextField, tap } from '../components/ui';
import { isApiScopeCurrent, API_OVERRIDE_ALLOWED, clearServerHistory, healthCheck } from '../services/api';
import { clearCachedHistory } from '../services/storage';
import { PRIVACY_URL, PRIVACY_URL_CONFIGURED } from '../config';
import type { Lang, ThemeMode } from '../types';

export default function SettingsScreen() {
  const { theme, settings, setLang, setThemeMode, setConsent, setApiBase, useDetectedApiBase, isDark, apiScope } = useApp();
  const t = useT();

  const [apiDraft, setApiDraft] = useState(settings.apiBase);
  const [testing, setTesting] = useState(false);
  const [status, setStatus] = useState<{ ok: boolean; message: string } | null>(null);

  // The stored base can change underneath the draft (auto-detect on launch).
  useEffect(() => {
    setApiDraft(settings.apiBase);
  }, [settings.apiBase]);

  const runHealthCheck = async (value: string) => {
    setTesting(true);
    setStatus(null);
    const ok = await healthCheck(value);
    if (!isApiScopeCurrent(apiScope)) return;
    setTesting(false);
    setStatus({ ok, message: ok ? t('connected') : t('connectionFailed') });
  };

  const testServer = () => {
    const value = apiDraft.trim().replace(/\/+$/, '');
    if (value) return runHealthCheck(value);
    return Promise.resolve();
  };

  const saveServer = async () => {
    const value = apiDraft.trim().replace(/\/+$/, '');
    if (!value) return;
    setApiBase(value);
    setApiDraft(value);
    if (isApiScopeCurrent(apiScope)) await runHealthCheck(value);
  };

  const resetServer = () => {
    tap();
    useDetectedApiBase();
    setStatus(null);
  };

  const clearLocal = () => {
    Alert.alert(t('clearLocalData'), t('clearLocalConfirm'), [
      { text: t('cancel'), style: 'cancel' },
      {
        text: t('delete'),
        style: 'destructive',
        onPress: async () => {
          if (!isApiScopeCurrent(apiScope)) return;
          await clearCachedHistory(apiScope);
          if (!isApiScopeCurrent(apiScope)) return;
          setStatus({ ok: true, message: t('cleared') });
        },
      },
    ]);
  };

  const clearServer = () => {
    Alert.alert(t('clearServerData'), t('clearServerConfirm'), [
      { text: t('cancel'), style: 'cancel' },
      {
        text: t('delete'),
        style: 'destructive',
        onPress: async () => {
          if (!isApiScopeCurrent(apiScope)) return;
          try {
            await clearServerHistory();
            if (!isApiScopeCurrent(apiScope)) return;
            await clearCachedHistory(apiScope);
            if (!isApiScopeCurrent(apiScope)) return;
            setStatus({ ok: true, message: t('cleared') });
          } catch {
            if (!isApiScopeCurrent(apiScope)) return;
            setStatus({ ok: false, message: t('errorServer') });
          }
        },
      },
    ]);
  };

  const version = APP_VERSION;

  return (
    <Screen>
      <SafeAreaView edges={['top']} style={{ flex: 1 }}>
        <ScrollView contentContainerStyle={{ paddingHorizontal: space(5), paddingBottom: 130 }} showsVerticalScrollIndicator={false}>
          <View style={{ paddingTop: space(2), marginBottom: space(5) }}>
            <Text style={theme.type.display}>{t('settingsTitle')}</Text>
          </View>

          {/* The endpoint is baked in at build time for release builds, so the
              server field is a developer tool, not a user setting. */}
          {API_OVERRIDE_ALLOWED ? (
          <Card style={{ marginBottom: space(4) }}>
            <SectionHeader title={t('serverTitle')} />
            <Text style={{ ...theme.type.caption, marginBottom: space(3) }}>{t('serverDesc')}</Text>
            <TextField
              label={t('apiBaseLabel')}
              value={apiDraft}
              onChangeText={setApiDraft}
              autoCapitalize="none"
              autoCorrect={false}
              keyboardType="url"
              placeholder="http://192.168.1.10:3006"
              onSubmitEditing={saveServer}
            />
            <View style={{ flexDirection: 'row', gap: space(2), marginTop: space(3) }}>
              <GhostButton label={testing ? t('testing') : t('test')} icon="pulse-outline" onPress={testServer} disabled={testing} style={{ flex: 1 }} />
              <GhostButton
                label={t('save')}
                icon="checkmark"
                onPress={saveServer}
                disabled={testing}
                style={{ flex: 1 }}
              />
            </View>
            <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6, marginTop: space(3) }}>
              <Ionicons
                name={settings.apiBaseAuto ? 'sparkles-outline' : 'lock-closed-outline'}
                size={13}
                color={theme.colors.muted}
              />
              <Text style={{ ...theme.type.caption, flex: 1 }}>
                {settings.apiBaseAuto ? t('autoDetected') : t('manualOverride')}
              </Text>
            </View>
            {!settings.apiBaseAuto ? (
              <GhostButton
                label={t('autoDetect')}
                icon="refresh-outline"
                onPress={resetServer}
                style={{ marginTop: space(2) }}
              />
            ) : null}
            {status ? (
              <View style={{ flexDirection: 'row', gap: 6, alignItems: 'center', marginTop: space(3) }}>
                <Ionicons
                  name={status.ok ? 'checkmark-circle' : 'alert-circle'}
                  size={15}
                  color={status.ok ? theme.colors.brand : theme.colors.danger}
                />
                <Text style={{
                  fontSize: 12,
                  fontWeight: '600',
                  color: status.ok ? theme.colors.brand : theme.colors.danger,
                  flex: 1,
                }}>
                  {status.message}
                </Text>
              </View>
            ) : null}
          </Card>
          ) : null}

          <Card style={{ marginBottom: space(4) }}>
            <SectionHeader title={t('languageTitle')} />
            <Text style={{ ...theme.type.caption, marginBottom: space(3) }}>{t('languageDesc')}</Text>
            <Segmented<Lang>
              columns={2}
              options={[
                { value: 'en', label: t('english') },
                { value: 'zh', label: t('chinese') },
                { value: 'ms', label: t('malay') },
                { value: 'ta', label: t('tamil') },
              ]}
              value={settings.lang}
              onChange={(value) => {
                tap();
                setLang(value);
              }}
            />
          </Card>

          <Card style={{ marginBottom: space(4) }}>
            <SectionHeader title={t('appearanceTitle')} />
            <Text style={{ ...theme.type.caption, marginBottom: space(3) }}>{t('appearanceDesc')}</Text>
            <Segmented<ThemeMode>
              options={[
                { value: 'system', label: t('systemTheme') },
                { value: 'light', label: t('lightTheme') },
                { value: 'dark', label: t('darkTheme') },
              ]}
              value={settings.themeMode}
              onChange={(value) => {
                tap();
                setThemeMode(value);
              }}
            />
          </Card>

          <Card style={{ marginBottom: space(4) }}>
            <SectionHeader title={t('privacyTitle')} />
            <View style={{ flexDirection: 'row', alignItems: 'flex-start', gap: space(3) }}>
              <View style={{ flex: 1 }}>
                <Text style={{ fontSize: 14, fontWeight: '700', color: theme.colors.ink }}>{t('consentTitle')}</Text>
                <Text style={{ ...theme.type.caption, marginTop: 3, lineHeight: 18 }}>{t('consentDesc')}</Text>
              </View>
              <Switch
                value={settings.consent}
                onValueChange={(value) => {
                  tap();
                  setConsent(value);
                }}
                trackColor={{ false: theme.colors.surface3, true: theme.colors.brand }}
                thumbColor={Platform.OS === 'android' ? (isDark ? '#E9F2EE' : '#FFFFFF') : undefined}
              />
            </View>
            {!settings.consent ? (
              <Text style={{ ...theme.type.caption, marginTop: space(3), color: theme.colors.warn }}>
                {t('consentOff')}
              </Text>
            ) : null}
            {PRIVACY_URL_CONFIGURED ? (
              <GhostButton
                label={t('privacyPolicyLink')}
                icon="document-text-outline"
                onPress={() => {
                  tap();
                  Linking.openURL(PRIVACY_URL).catch(() => undefined);
                }}
                style={{ marginTop: space(3) }}
              />
            ) : null}
          </Card>

          <Card style={{ marginBottom: space(4) }}>
            <SectionHeader title={t('dataTitle')} />
            <View style={{ gap: space(2) }}>
              <GhostButton label={t('clearLocalData')} icon="phone-portrait-outline" onPress={clearLocal} />
              <GhostButton label={t('clearServerData')} icon="trash-outline" danger onPress={clearServer} />
            </View>
          </Card>

          <Card>
            <SectionHeader title={t('aboutTitle')} />
            <Text style={{ ...theme.type.caption, lineHeight: 19, marginBottom: space(3) }}>{t('aboutText')}</Text>
            <InfoRow label={t('versionLabel')} value={version} />
            <InfoRow label={t('platformLabel')} value={`${Platform.OS} ${Platform.Version}`} />
            {API_OVERRIDE_ALLOWED ? (
              <InfoRow label={t('serverVersionLabel')} value={settings.apiBase.replace(/^https?:\/\//, '')} />
            ) : null}
          </Card>
        </ScrollView>
      </SafeAreaView>
    </Screen>
  );
}

function InfoRow({ label, value }: { label: string; value: string }) {
  const { theme } = useApp();
  return (
    <View style={{
      flexDirection: 'row',
      justifyContent: 'space-between',
      alignItems: 'center',
      paddingVertical: space(2),
      borderTopWidth: StyleSheet.hairlineWidth,
      borderTopColor: theme.colors.line,
      gap: space(3),
    }}>
      <Text style={{ ...theme.type.caption }}>{label}</Text>
      <Text numberOfLines={1} style={{ fontSize: 12, fontWeight: '700', color: theme.colors.inkSoft, flex: 1, textAlign: 'right' }}>
        {value}
      </Text>
    </View>
  );
}
