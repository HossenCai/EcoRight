import { useMemo, useRef, useState, type ComponentRef } from 'react';
import {
  Alert,
  Image,
  KeyboardAvoidingView,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  View,
} from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import Ionicons from '@expo/vector-icons/Ionicons';
import { LinearGradient } from 'expo-linear-gradient';
import type { NativeStackScreenProps } from '@react-navigation/native-stack';
import { useApp } from '../state/AppProvider';
import { categoryLabel, localizedField, useT } from '../i18n';
import { categoryStyle, radius, space } from '../theme';
import { Card, PrimaryButton, Screen, TextField, tap } from '../components/ui';
import { ResultItemCard } from '../components/ResultItemCard';
import { isApiScopeCurrent, classifyImage, logConversation, logEvent, sendFeedback } from '../services/api';
import { classifyErrorKey, describeClassifyError } from '../services/errors';
import type { FeedbackPayload } from '../types';
import type { RootStackParamList } from '../navigation';

type Props = NativeStackScreenProps<RootStackParamList, 'Result'>;

export default function ResultScreen({ navigation, route }: Props) {
  const { theme, settings, apiScope } = useApp();
  const t = useT();
  const { imageUri, question: initialQuestion } = route.params;

  const [response, setResponse] = useState(route.params.response);
  const [followUp, setFollowUp] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const scrollRef = useRef<ComponentRef<typeof ScrollView>>(null);

  const results = response.results || [];
  const avgConfidence = useMemo(() => {
    if (!results.length) return 0;
    return results.reduce((sum, item) => sum + (Number(item.confidence) || 0), 0) / results.length;
  }, [results]);

  const first = results[0];
  const firstMeta = categoryStyle(first?.category, theme.colors);

  const handleFeedback = async (payload: Omit<FeedbackPayload, 'record_id'>) => {
    if (!isApiScopeCurrent(apiScope) || !response.record_id) return;
    try {
      await sendFeedback({ record_id: response.record_id, ...payload });
      if (!isApiScopeCurrent(apiScope)) return;
      tap();
    } catch {
      if (!isApiScopeCurrent(apiScope)) return;
      Alert.alert(t('errorServer'));
      throw new Error('feedback failed');
    }
  };

  const askFollowUp = async () => {
    if (!followUp.trim()) return;
    setLoading(true);
    setError(null);
    tap();

    try {
      const next = await classifyImage({ uri: imageUri }, followUp);
      if (!isApiScopeCurrent(apiScope)) return;
      logEvent('event', 'classify_success');
      setResponse(next);
      logConversation(next.record_id, followUp, summaryOf(next)).catch(() => {});
      setFollowUp('');
    } catch (err) {
      if (!isApiScopeCurrent(apiScope)) return;
      console.warn('[classify] follow-up failed:', describeClassifyError(err));
      setError(t(classifyErrorKey(err)));
    } finally {
      if (isApiScopeCurrent(apiScope)) setLoading(false);
    }
  };

  const summaryOf = (value: typeof response) => {
    const item = value.results?.[0];
    if (!item) return '';
    const name = localizedField(item, 'item', settings.lang);
    const meta = categoryStyle(item.category, theme.colors);
    const label = categoryLabel(meta, settings.lang);
    const reason = localizedField(item, 'reason', settings.lang);
    return `${name}: ${label}. ${reason}`;
  };

  return (
    <Screen>
      <SafeAreaView edges={['top']} style={{ flex: 1 }}>
        {/* Wraps instead of squeezing: Tamil/Malay titles and category labels are
            far wider than English, and a fixed row used to crush the title into
            a one-word-per-line column. */}
        <View style={{
          flexDirection: 'row',
          alignItems: 'center',
          flexWrap: 'wrap',
          paddingHorizontal: space(5),
          paddingVertical: space(2),
          gap: space(3),
        }}>
          <Pressable
            onPress={() => navigation.goBack()}
            hitSlop={10}
            style={{
              width: 40, height: 40, borderRadius: radius.md, alignItems: 'center', justifyContent: 'center',
              backgroundColor: theme.colors.surface, borderWidth: StyleSheet.hairlineWidth, borderColor: theme.colors.line,
            }}
          >
            <Ionicons name="chevron-back" size={21} color={theme.colors.ink} />
          </Pressable>
          <View style={{ flexGrow: 0, flexShrink: 1, minWidth: 170 }}>
            <Text style={{ ...theme.type.headline, fontSize: 19 }}>{t('resultTitle')}</Text>
            <Text style={theme.type.caption}>{t('resultSub')}</Text>
          </View>
          {/* Zero-basis spacer: keeps the badge on the same row while the title
              still has its natural width, and lets the badge drop to the next
              line only when the two really do not fit (Tamil). */}
          <View style={{ flexGrow: 1, flexBasis: 0 }} />
          {first ? (
            <View style={{
              backgroundColor: firstMeta.soft,
              paddingHorizontal: 11,
              paddingVertical: 6,
              borderRadius: radius.pill,
              flexDirection: 'row',
              alignItems: 'center',
              gap: 5,
              flexShrink: 1,
            }}>
              <View style={{ width: 6, height: 6, borderRadius: 3, backgroundColor: firstMeta.color }} />
              <Text style={{ color: firstMeta.color, fontSize: 11, fontWeight: '800' }}>
                {categoryLabel(firstMeta, settings.lang)}
              </Text>
            </View>
          ) : null}
        </View>

        {/* iOS: the ScrollView adjusts its own insets and scrolls the focused
            input above the keyboard. Android has no such prop, so the
            KeyboardAvoidingView shrinks the scroll area and the input scrolls
            itself into view on focus. Doing both on iOS would double the inset. */}
        <KeyboardAvoidingView
          style={{ flex: 1 }}
          behavior={Platform.OS === 'android' ? 'padding' : undefined}
        >
          <ScrollView
            ref={scrollRef}
            contentContainerStyle={{ paddingHorizontal: space(5), paddingBottom: 60 }}
            showsVerticalScrollIndicator={false}
            keyboardShouldPersistTaps="handled"
            keyboardDismissMode="interactive"
            automaticallyAdjustKeyboardInsets
          >
            <View style={{ borderRadius: radius.xl, overflow: 'hidden', marginTop: space(2) }}>
              <Image source={{ uri: imageUri }} style={{ width: '100%', height: 230 }} resizeMode="cover" />
              <LinearGradient
                colors={['transparent', 'rgba(4,15,12,0.72)']}
                style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height: 110 }}
              />
              {initialQuestion ? (
                <View style={{ position: 'absolute', left: space(4), right: space(4), bottom: space(3.5) }}>
                  <Text style={{ color: 'rgba(255,255,255,0.75)', fontSize: 10, fontWeight: '800', letterSpacing: 1 }}>
                    {t('questionLabel').toUpperCase()}
                  </Text>
                  <Text numberOfLines={2} style={{ color: '#FFFFFF', fontSize: 14, fontWeight: '600', marginTop: 2 }}>
                    {initialQuestion}
                  </Text>
                </View>
              ) : null}
            </View>

            <View style={{
              flexDirection: 'row',
              gap: 1,
              marginTop: space(4),
              backgroundColor: theme.colors.line,
              borderRadius: radius.md,
              overflow: 'hidden',
              borderWidth: StyleSheet.hairlineWidth,
              borderColor: theme.colors.line,
            }}>
              <SummaryCell value={`${response.processing_time_ms || 0} ms`} label={t('processingTime')} />
              <SummaryCell value={`${Math.round(avgConfidence * 100)}%`} label={t('avgConfidence')} />
              <SummaryCell value={String(results.length)} label={t('itemsFound')} />
            </View>

            <View style={{ gap: space(3), marginTop: space(4) }}>
              {results.map((item, index) => (
                <ResultItemCard
                  key={`${item.item}-${index}`}
                  item={item}
                  recordId={response.record_id}
                  onFeedback={handleFeedback}
                />
              ))}
            </View>

            {error ? (
              <View style={{
                marginTop: space(3),
                padding: space(3),
                borderRadius: radius.md,
                backgroundColor: theme.colors.dangerSoft,
                gap: space(2),
              }}>
                <Text style={{ color: theme.colors.danger, fontSize: 13, fontWeight: '600' }}>{error}</Text>
                {followUp.trim() ? (
                  <Pressable onPress={askFollowUp} disabled={loading} hitSlop={8} style={{ alignSelf: 'flex-start' }}>
                    <Text style={{ color: theme.colors.danger, fontSize: 13, fontWeight: '800', textDecorationLine: 'underline' }}>
                      {t('retry')}
                    </Text>
                  </Pressable>
                ) : null}
              </View>
            ) : null}

            <Card style={{ marginTop: space(4) }}>
              <Text style={theme.type.headline}>{t('followTitle')}</Text>
              <Text style={{ ...theme.type.caption, marginTop: 3, marginBottom: space(3) }}>{t('followSub')}</Text>
              <View style={{ flexDirection: 'row', gap: space(2), alignItems: 'flex-end' }}>
                {/* TextField renders a wrapper View, so the flex belongs on a
                    wrapper here — putting it on the input let the row overflow. */}
                <View style={{ flex: 1 }}>
                  <TextField
                    value={followUp}
                    onChangeText={setFollowUp}
                    placeholder={t('followPlaceholder')}
                    style={{ minHeight: 46 }}
                    returnKeyType="send"
                    onSubmitEditing={askFollowUp}
                    onFocus={() => {
                      if (Platform.OS !== 'android') return;
                      // The keyboard animation finishes after focus; scroll once
                      // it has, otherwise the card is still measured too low.
                      setTimeout(() => scrollRef.current?.scrollToEnd({ animated: true }), 250);
                    }}
                  />
                </View>
                <PrimaryButton
                  label={loading ? t('followLoading') : t('askAgain')}
                  loading={loading}
                  onPress={askFollowUp}
                  style={{ minWidth: 96 }}
                />
              </View>
            </Card>
          </ScrollView>
        </KeyboardAvoidingView>
      </SafeAreaView>
    </Screen>
  );
}

function SummaryCell({ value, label }: { value: string; label: string }) {
  const { theme } = useApp();
  return (
    <View style={{ flex: 1, backgroundColor: theme.colors.surface, paddingVertical: space(3), paddingHorizontal: space(3) }}>
      <Text style={{ fontSize: 18, fontWeight: '800', letterSpacing: -0.4, color: theme.colors.ink }}>{value}</Text>
      <Text style={{ ...theme.type.label, marginTop: 2, fontSize: 9 }}>{label}</Text>
    </View>
  );
}
