import { useState } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import Ionicons from '@expo/vector-icons/Ionicons';
import { useApp } from '../state/AppProvider';
import { categoryLabel, localizedField, useT } from '../i18n';
import { categoryStyle, radius, space } from '../theme';
import { ConfidenceBar, PrimaryButton, tap, TextField } from './ui';
import type { ClassificationResult, FeedbackPayload } from '../types';

const CATEGORY_OPTIONS = [
  { key: 'Recyclable', en: 'Recyclable', zh: '可回收物', ms: 'Boleh dikitar semula', ta: 'மறுசுழற்சி செய்யக்கூடியது' },
  { key: 'Non-recyclable', en: 'Non-recyclable', zh: '不可回收物', ms: 'Tidak boleh dikitar', ta: 'மறுசுழற்சி செய்ய முடியாதது' },
  { key: 'Garden waste', en: 'Garden waste', zh: '花园垃圾', ms: 'Sisa taman', ta: 'தோட்டக் கழிவு' },
  { key: 'Special waste', en: 'Special waste', zh: '特殊垃圾', ms: 'Sisa khas', ta: 'சிறப்புக் கழிவு' },
];

export function ResultItemCard({
  item,
  recordId,
  onFeedback,
}: {
  item: ClassificationResult;
  recordId?: string;
  onFeedback?: (payload: Omit<FeedbackPayload, 'record_id'>) => Promise<void>;
}) {
  const { theme, settings } = useApp();
  const t = useT();
  const meta = categoryStyle(item.category, theme.colors);

  const [rating, setRating] = useState<'up' | 'down' | null>(null);
  const [done, setDone] = useState(false);
  const [showCorrection, setShowCorrection] = useState(false);
  const [category, setCategory] = useState(item.category);
  const [note, setNote] = useState('');
  const [busy, setBusy] = useState(false);

  const name = localizedField(item, 'item', settings.lang);
  const secondary = settings.lang === 'en' ? item.item_zh : item.item;
  const reason = localizedField(item, 'reason', settings.lang);
  const instructions = localizedField(item, 'instructions', settings.lang);

  const submitFeedback = async (payload: Omit<FeedbackPayload, 'record_id'>) => {
    if (!onFeedback) return;
    setBusy(true);
    try {
      await onFeedback(payload);
      setDone(true);
    } catch {
      // Parent surfaces the error; keep the controls usable.
    } finally {
      setBusy(false);
    }
  };

  return (
    <View style={[
      {
        backgroundColor: theme.colors.surface,
        borderColor: theme.colors.line,
        borderWidth: StyleSheet.hairlineWidth,
        borderLeftWidth: 4,
        borderLeftColor: meta.color,
        borderRadius: radius.lg,
        padding: space(4),
      },
      theme.shadow.card,
    ]}>
      {/* Wraps for long languages: the pill drops under the name instead of
          squeezing it into a one-word-per-line column. */}
      <View style={{ flexDirection: 'row', justifyContent: 'space-between', flexWrap: 'wrap', gap: space(3) }}>
        <View style={{ flexGrow: 0, flexShrink: 1, minWidth: 150 }}>
          <Text style={theme.type.headline}>{name}</Text>
          {secondary && secondary !== name ? (
            <Text style={{ ...theme.type.caption, marginTop: 1 }}>{secondary}</Text>
          ) : null}
        </View>
        <View style={{
          backgroundColor: meta.soft,
          paddingHorizontal: 10,
          paddingVertical: 5,
          borderRadius: radius.pill,
          flexDirection: 'row',
          alignItems: 'center',
          gap: 5,
          alignSelf: 'flex-start',
          marginLeft: 'auto',
          flexShrink: 1,
        }}>
          <View style={{ width: 6, height: 6, borderRadius: 3, backgroundColor: meta.color }} />
          <Text style={{ color: meta.color, fontSize: 11, fontWeight: '800' }}>
            {categoryLabel(meta, settings.lang)}
          </Text>
        </View>
      </View>

      <View style={{ flexDirection: 'row', alignItems: 'center', flexWrap: 'wrap', gap: space(3), marginTop: space(3) }}>
        <View style={{
          flexDirection: 'row',
          alignItems: 'center',
          gap: 7,
          backgroundColor: meta.soft,
          paddingHorizontal: 12,
          paddingVertical: 8,
          borderRadius: radius.sm,
          flexShrink: 1,
        }}>
          <View style={{ width: 14, height: 14, borderRadius: 4, backgroundColor: meta.color }} />
          <Text style={{ color: meta.color, fontSize: 13, fontWeight: '800', flexShrink: 1 }}>
            {item.bin || (categoryLabel(meta, settings.lang))}
          </Text>
        </View>
        <View style={{ flex: 1, minWidth: 110 }}>
          <ConfidenceBar value={item.confidence} color={meta.color} showLabel />
        </View>
      </View>

      <View style={{ marginTop: space(3), gap: space(2) }}>
        <Text style={theme.type.body}>
          <Text style={{ fontWeight: '800', color: theme.colors.ink }}>{t('why')}: </Text>
          {reason || '—'}
        </Text>
        {instructions ? (
          <View style={{
            borderLeftWidth: 3,
            borderLeftColor: theme.colors.line,
            paddingLeft: space(3),
            paddingVertical: 2,
          }}>
            <Text style={{ ...theme.type.caption, fontWeight: '800', color: theme.colors.inkSoft, marginBottom: 2 }}>
              {t('beforeBin')}
            </Text>
            <Text style={{ ...theme.type.caption, lineHeight: 19 }}>{instructions}</Text>
          </View>
        ) : null}
      </View>

      {recordId && onFeedback ? (
        <View style={{
          borderTopWidth: StyleSheet.hairlineWidth,
          borderTopColor: theme.colors.line,
          marginTop: space(3.5),
          paddingTop: space(3),
        }}>
          {done ? (
            <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
              <Ionicons name="checkmark-circle" size={16} color={theme.colors.brand} />
              <Text style={{ ...theme.type.caption, color: theme.colors.brand, fontWeight: '700' }}>
                {rating ? t('feedbackThanks') : t('correctionThanks')}
              </Text>
            </View>
          ) : (
            <>
              <View style={{ flexDirection: 'row', alignItems: 'center', gap: space(2), flexWrap: 'wrap' }}>
                <Text style={{ ...theme.type.caption, fontWeight: '600' }}>{t('wasThisRight')}</Text>
                <FeedbackChip
                  icon="checkmark"
                  label={t('yes')}
                  active={rating === 'up'}
                  onPress={() => {
                    tap();
                    setRating('up');
                    submitFeedback({ rating: 'up' });
                  }}
                />
                <FeedbackChip
                  icon="close"
                  label={t('no')}
                  active={rating === 'down'}
                  onPress={() => {
                    tap();
                    setRating('down');
                    submitFeedback({ rating: 'down' });
                  }}
                />
                <FeedbackChip
                  icon="create-outline"
                  label={t('correctIt')}
                  active={showCorrection}
                  onPress={() => {
                    tap();
                    setShowCorrection((v) => !v);
                  }}
                />
              </View>

              {showCorrection ? (
                <View style={{
                  marginTop: space(3),
                  padding: space(3),
                  borderRadius: radius.md,
                  backgroundColor: theme.colors.surface2,
                  gap: space(2.5),
                }}>
                  <Text style={{ ...theme.type.caption, fontWeight: '800', color: theme.colors.ink }}>
                    {t('correctTitle')}
                  </Text>
                  <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 6 }}>
                    {CATEGORY_OPTIONS.map((option) => {
                      const active = category === option.key;
                      const optionMeta = categoryStyle(option.key, theme.colors);
                      return (
                        <Pressable
                          key={option.key}
                          onPress={() => setCategory(option.key)}
                          style={{
                            paddingHorizontal: 10,
                            paddingVertical: 6,
                            borderRadius: radius.pill,
                            backgroundColor: active ? optionMeta.soft : theme.colors.surface,
                            borderWidth: StyleSheet.hairlineWidth,
                            borderColor: active ? optionMeta.color : theme.colors.line,
                          }}
                        >
                          <Text style={{
                            fontSize: 12,
                            fontWeight: '700',
                            color: active ? optionMeta.color : theme.colors.muted,
                          }}>
                            {categoryLabel(option, settings.lang)}
                          </Text>
                        </Pressable>
                      );
                    })}
                  </View>
                  <TextField
                    value={note}
                    onChangeText={setNote}
                    placeholder={t('correctNote')}
                    multiline
                    style={{ minHeight: 44, paddingTop: space(2.5) }}
                  />
                  <PrimaryButton
                    label={t('submit')}
                    loading={busy}
                    onPress={() => submitFeedback({ corrected_category: category, comment: note.trim() || undefined })}
                  />
                </View>
              ) : null}
            </>
          )}
        </View>
      ) : null}
    </View>
  );
}

function FeedbackChip({
  icon,
  label,
  active,
  onPress,
}: {
  icon: keyof typeof Ionicons.glyphMap;
  label: string;
  active: boolean;
  onPress: () => void;
}) {
  const { theme } = useApp();
  return (
    <Pressable
      onPress={onPress}
      style={{
        flexDirection: 'row',
        alignItems: 'center',
        gap: 4,
        paddingHorizontal: 10,
        paddingVertical: 5,
        borderRadius: radius.pill,
        borderWidth: StyleSheet.hairlineWidth,
        borderColor: active ? theme.colors.brand : theme.colors.line,
        backgroundColor: active ? theme.colors.brandSoft : theme.colors.surface,
      }}
    >
      <Ionicons name={icon} size={12} color={active ? theme.colors.brand : theme.colors.muted} />
      <Text style={{
        fontSize: 11,
        fontWeight: '700',
        color: active ? theme.colors.brandInk : theme.colors.inkSoft,
      }}>
        {label}
      </Text>
    </Pressable>
  );
}
