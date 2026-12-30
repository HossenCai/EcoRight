import { useCallback, useMemo, useState } from 'react';
import {
  Alert,
  Image,
  Pressable,
  RefreshControl,
  ScrollView,
  StyleSheet,
  Text,
  View,
} from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import Ionicons from '@expo/vector-icons/Ionicons';
import { useFocusEffect, useNavigation } from '@react-navigation/native';
import { useApp } from '../state/AppProvider';
import { categoryLabel, formatDateTime, localizedField, useT } from '../i18n';
import { categoryStyle, radius, space } from '../theme';
import { CategoryPill, EmptyState, Screen, TextField, tap } from '../components/ui';
import { isApiScopeCurrent, absoluteUrl, deleteHistory, getHistory } from '../services/api';
import { cacheHistory, loadCachedHistory } from '../services/storage';
import type { HistoryItem } from '../types';

const FILTERS = [
  { key: '', en: 'All', zh: '全部', ms: 'Semua', ta: 'அனைத்தும்' },
  { key: 'recyclable', en: 'Recyclable', zh: '可回收物', ms: 'Boleh dikitar', ta: 'மறுசுழற்சி' },
  { key: 'non-recyclable', en: 'Non-recyclable', zh: '不可回收物', ms: 'Tidak boleh dikitar', ta: 'மறுசுழற்சி இல்லை' },
  { key: 'garden', en: 'Garden', zh: '花园垃圾', ms: 'Sisa taman', ta: 'தோட்டக் கழிவு' },
  { key: 'special', en: 'Special', zh: '特殊垃圾', ms: 'Sisa khas', ta: 'சிறப்புக் கழிவு' },
];

export default function HistoryScreen() {
  const { theme, settings, apiScope } = useApp();
  const t = useT();
  const navigation = useNavigation<any>();

  const [items, setItems] = useState<HistoryItem[]>([]);
  const [search, setSearch] = useState('');
  const [filter, setFilter] = useState('');
  const [refreshing, setRefreshing] = useState(false);
  const [offline, setOffline] = useState(false);

  const load = useCallback(async () => {
    try {
      const data = await getHistory(200);
      if (!isApiScopeCurrent(apiScope)) return;
      setItems(data);
      setOffline(false);
      cacheHistory(apiScope, data);
    } catch {
      const cached = await loadCachedHistory(apiScope);
      if (!isApiScopeCurrent(apiScope)) return;
      setItems(cached);
      setOffline(true);
    }
  }, [apiScope]);

  useFocusEffect(useCallback(() => {
    load();
  }, [load]));

  const onRefresh = async () => {
    setRefreshing(true);
    await load();
    if (isApiScopeCurrent(apiScope)) setRefreshing(false);
  };

  const filtered = useMemo(() => {
    const query = search.trim().toLowerCase();
    return items.filter((item) => {
      if (filter) {
        const match = item.results?.some((r) => categoryStyle(r.category, theme.colors).key === filter);
        if (!match) return false;
      }
      if (query) {
        const haystack = [
          item.original_filename,
          item.text_query || '',
          ...(item.results || []).map((r) => `${r.item} ${r.item_zh} ${r.category} ${r.reason}`),
        ].join(' ').toLowerCase();
        if (!haystack.includes(query)) return false;
      }
      return true;
    });
  }, [items, search, filter, theme.colors]);

  const remove = (item: HistoryItem) => {
    Alert.alert(t('deleteScanTitle'), t('deleteScanText'), [
      { text: t('cancel'), style: 'cancel' },
      {
        text: t('delete'),
        style: 'destructive',
        onPress: async () => {
          if (!isApiScopeCurrent(apiScope)) return;
          try {
            await deleteHistory(item.file_id);
            if (!isApiScopeCurrent(apiScope)) return;
            const next = items.filter((entry) => entry.file_id !== item.file_id);
            setItems(next);
            cacheHistory(apiScope, next);
            tap();
          } catch {
            if (!isApiScopeCurrent(apiScope)) return;
            Alert.alert(t('errorServer'));
          }
        },
      },
    ]);
  };

  return (
    <Screen>
      <SafeAreaView edges={['top']} style={{ flex: 1 }}>
        <ScrollView
          contentContainerStyle={{ paddingHorizontal: space(5), paddingBottom: 130 }}
          showsVerticalScrollIndicator={false}
          refreshControl={
            <RefreshControl refreshing={refreshing} onRefresh={onRefresh} tintColor={theme.colors.brand} />
          }
          keyboardShouldPersistTaps="handled"
        >
          <View style={{ paddingTop: space(2), marginBottom: space(4) }}>
            <Text style={theme.type.display}>{t('historyTitle')}</Text>
            <Text style={{ ...theme.type.body, marginTop: 4 }}>{t('historySub')}</Text>
          </View>

          {offline ? (
            <View style={{
              flexDirection: 'row',
              gap: 6,
              alignItems: 'center',
              backgroundColor: theme.colors.warnSoft,
              padding: space(2.5),
              borderRadius: radius.md,
              marginBottom: space(3),
            }}>
              <Ionicons name="cloud-offline-outline" size={14} color={theme.colors.warn} />
              <Text style={{ color: theme.colors.warn, fontSize: 12, fontWeight: '600', flex: 1 }}>
                {t('offlineHistory')}
              </Text>
            </View>
          ) : null}

          <TextField
            value={search}
            onChangeText={setSearch}
            placeholder={t('search')}
            autoCorrect={false}
            autoCapitalize="none"
            style={{ marginBottom: space(3) }}
          />

          <ScrollView horizontal showsHorizontalScrollIndicator={false} contentContainerStyle={{ gap: 6, paddingBottom: space(3) }}>
            {FILTERS.map((option) => {
              const active = filter === option.key;
              return (
                <Pressable
                  key={option.key || 'all'}
                  onPress={() => {
                    tap();
                    setFilter(option.key);
                  }}
                  style={{
                    paddingHorizontal: 13,
                    paddingVertical: 7,
                    borderRadius: radius.pill,
                    backgroundColor: active ? theme.colors.ink : theme.colors.surface,
                    borderWidth: StyleSheet.hairlineWidth,
                    borderColor: active ? theme.colors.ink : theme.colors.line,
                  }}
                >
                  <Text style={{
                    fontSize: 12,
                    fontWeight: '700',
                    color: active ? theme.colors.bg : theme.colors.muted,
                  }}>
                    {categoryLabel(option, settings.lang)}
                  </Text>
                </Pressable>
              );
            })}
          </ScrollView>

          {filtered.length === 0 ? (
            <EmptyState
              icon="time-outline"
              title={items.length ? t('noData') : t('emptyHistoryTitle')}
              text={items.length ? undefined : t('emptyHistoryText')}
              actionLabel={items.length ? undefined : t('tabScan')}
              onAction={() => navigation.navigate('Scan')}
            />
          ) : (
            <View style={{ gap: space(2.5) }}>
              {filtered.map((item) => {
                const first = item.results?.[0];
                const name = first
                  ? (localizedField(first, 'item', settings.lang))
                  : item.original_filename;
                return (
                  <Pressable
                    key={item.file_id}
                    onPress={() => {
                      tap();
                      navigation.navigate('HistoryDetail', { item });
                    }}
                    onLongPress={() => remove(item)}
                    style={({ pressed }) => ({
                      flexDirection: 'row',
                      gap: space(3),
                      alignItems: 'center',
                      backgroundColor: theme.colors.surface,
                      borderWidth: StyleSheet.hairlineWidth,
                      borderColor: theme.colors.line,
                      borderRadius: radius.md,
                      padding: space(2.5),
                      opacity: pressed ? 0.9 : 1,
                    })}
                  >
                    <Image
                      source={{ uri: absoluteUrl(item.file_url) }}
                      style={{ width: 62, height: 62, borderRadius: radius.sm, backgroundColor: theme.colors.surface2 }}
                      resizeMode="cover"
                    />
                    <View style={{ flex: 1, gap: 3 }}>
                      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
                        <Text numberOfLines={2} style={{ flex: 1, fontSize: 14, fontWeight: '700', color: theme.colors.ink }}>
                          {name}
                        </Text>
                        <Text style={{ ...theme.type.caption, fontSize: 10, flexShrink: 0 }}>{formatDateTime(item.uploaded_at, settings.lang)}</Text>
                      </View>
                      {item.text_query ? (
                        <Text numberOfLines={1} style={{ ...theme.type.caption, fontSize: 11 }}>
                          “{item.text_query}”
                        </Text>
                      ) : null}
                      <View style={{ flexDirection: 'row', gap: 5, flexWrap: 'wrap', marginTop: 1 }}>
                        {first ? <CategoryPill category={first.category} compact /> : null}
                        {item.results && item.results.length > 1 ? (
                          <View style={{
                            backgroundColor: theme.colors.surface2,
                            borderRadius: radius.pill,
                            paddingHorizontal: 7,
                            paddingVertical: 3,
                          }}>
                            <Text style={{ fontSize: 10, fontWeight: '700', color: theme.colors.muted }}>
                              +{item.results.length - 1}
                            </Text>
                          </View>
                        ) : null}
                      </View>
                    </View>
                    <Ionicons name="chevron-forward" size={16} color={theme.colors.muted} />
                  </Pressable>
                );
              })}
            </View>
          )}
        </ScrollView>
      </SafeAreaView>
    </Screen>
  );
}
