import { useCallback, useMemo, useState } from 'react';
import { ScrollView, Text, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import { useFocusEffect } from '@react-navigation/native';
import { useApp } from '../state/AppProvider';
import { categoryLabel, dateLocale, localizedField, useT } from '../i18n';
import { categoryStyle, space } from '../theme';
import { Card, EmptyState, Screen, SectionHeader, StatTile } from '../components/ui';
import { isApiScopeCurrent, getHistory } from '../services/api';
import { loadCachedHistory } from '../services/storage';
import type { HistoryItem } from '../types';

export default function InsightsScreen() {
  const { theme, settings, apiScope } = useApp();
  const t = useT();
  const [items, setItems] = useState<HistoryItem[]>([]);

  useFocusEffect(useCallback(() => {
    (async () => {
      try {
        const data = await getHistory();
        if (isApiScopeCurrent(apiScope)) setItems(data);
      } catch {
        const cached = await loadCachedHistory(apiScope);
        if (isApiScopeCurrent(apiScope)) setItems(cached);
      }
    })();
  }, [apiScope]));

  const stats = useMemo(() => {
    const allItems = items.flatMap((item) => item.results || []);
    const total = items.length;
    const itemCount = allItems.length;

    const categoryCounts = new Map<string, number>();
    allItems.forEach((item) => {
      const key = categoryStyle(item.category, theme.colors).key;
      categoryCounts.set(key, (categoryCounts.get(key) || 0) + 1);
    });

    const recyclable = categoryCounts.get('recyclable') || 0;
    const recyclablePct = itemCount ? Math.round((recyclable / itemCount) * 100) : 0;
    const avgConfidence = itemCount
      ? Math.round((allItems.reduce((sum, item) => sum + (Number(item.confidence) || 0), 0) / itemCount) * 100)
      : 0;

    const weekAgo = Date.now() - 7 * 24 * 60 * 60 * 1000;
    const weekCount = items.filter((item) => new Date(item.uploaded_at).getTime() >= weekAgo).length;

    const itemCounts = new Map<string, number>();
    allItems.forEach((item) => {
      const name = localizedField(item, 'item', settings.lang);
      itemCounts.set(name, (itemCounts.get(name) || 0) + 1);
    });
    const topItems = Array.from(itemCounts.entries()).sort((a, b) => b[1] - a[1]).slice(0, 6);

    const days: { label: string; count: number }[] = [];
    for (let i = 6; i >= 0; i -= 1) {
      const day = new Date();
      day.setHours(0, 0, 0, 0);
      day.setDate(day.getDate() - i);
      const next = new Date(day);
      next.setDate(next.getDate() + 1);
      const count = items.filter((item) => {
        const ts = new Date(item.uploaded_at).getTime();
        return ts >= day.getTime() && ts < next.getTime();
      }).length;
      days.push({
        label: day.toLocaleDateString(dateLocale(settings.lang), { weekday: 'short' }),
        count,
      });
    }

    const categories = Array.from(categoryCounts.entries())
      .map(([key, count]) => ({ key, count, meta: categoryStyle(key, theme.colors) }))
      .sort((a, b) => b.count - a.count);

    return {
      total,
      itemCount,
      recyclablePct,
      avgConfidence,
      weekCount,
      topItems,
      days,
      categories,
    };
  }, [items, settings.lang, theme.colors]);

  const maxTop = stats.topItems.length ? stats.topItems[0][1] : 1;
  const maxWeek = Math.max(1, ...stats.days.map((day) => day.count));

  return (
    <Screen>
      <SafeAreaView edges={['top']} style={{ flex: 1 }}>
        <ScrollView contentContainerStyle={{ paddingHorizontal: space(5), paddingBottom: 130 }} showsVerticalScrollIndicator={false}>
          <View style={{ paddingTop: space(2), marginBottom: space(5) }}>
            <Text style={theme.type.display}>{t('insightsTitle')}</Text>
            <Text style={{ ...theme.type.body, marginTop: 4 }}>{t('insightsSub')}</Text>
          </View>

          <View style={{ flexDirection: 'row', gap: space(2.5), marginBottom: space(2.5) }}>
            <StatTile label={t('totalScans')} value={String(stats.total)} sub={`${stats.itemCount} ${t('itemsLabel')}`} />
            <StatTile label={t('recyclable')} value={`${stats.recyclablePct}%`} />
          </View>
          <View style={{ flexDirection: 'row', gap: space(2.5), marginBottom: space(5) }}>
            <StatTile label={t('avgConfidenceLabel')} value={`${stats.avgConfidence}%`} />
            <StatTile label={t('thisWeek')} value={String(stats.weekCount)} sub={t('scansLabel')} />
          </View>

          {stats.itemCount === 0 ? (
            <EmptyState icon="stats-chart-outline" title={t('noData')} />
          ) : (
            <>
              <Card style={{ marginBottom: space(4) }}>
                <SectionHeader title={t('categoryMix')} />
                <View style={{ gap: space(3) }}>
                  {stats.categories.map((category) => {
                    const pct = stats.itemCount ? Math.round((category.count / stats.itemCount) * 100) : 0;
                    return (
                      <View key={category.key} style={{ gap: 5 }}>
                        <View style={{ flexDirection: 'row', justifyContent: 'space-between' }}>
                          <Text style={{ fontSize: 13, fontWeight: '600', color: theme.colors.inkSoft }}>
                            {categoryLabel(category.meta, settings.lang)}
                          </Text>
                          <Text style={{ fontSize: 12, fontWeight: '700', color: theme.colors.muted }}>
                            {category.count} · {pct}%
                          </Text>
                        </View>
                        <View style={{ height: 8, borderRadius: 4, backgroundColor: theme.colors.surface3, overflow: 'hidden' }}>
                          <View style={{ width: `${pct}%`, height: '100%', backgroundColor: category.meta.color, borderRadius: 4 }} />
                        </View>
                      </View>
                    );
                  })}
                </View>
              </Card>

              <Card style={{ marginBottom: space(4) }}>
                <SectionHeader title={t('topItems')} />
                <View style={{ gap: space(2.5) }}>
                  {stats.topItems.map(([name, count]) => (
                    <View key={name} style={{ flexDirection: 'row', alignItems: 'center', gap: space(3) }}>
                      {/* Name takes the leftover width: a fixed 110pt box cut
                          Tamil/Malay item names down to a few characters. */}
                      <Text numberOfLines={1} style={{ flex: 1, fontSize: 12, color: theme.colors.inkSoft }}>{name}</Text>
                      <View style={{ width: 90, height: 8, borderRadius: 4, backgroundColor: theme.colors.surface3, overflow: 'hidden' }}>
                        <View style={{ width: `${Math.round((count / maxTop) * 100)}%`, height: '100%', backgroundColor: theme.colors.brand, borderRadius: 4 }} />
                      </View>
                      <Text style={{ width: 22, textAlign: 'right', fontSize: 12, fontWeight: '700', color: theme.colors.muted }}>{count}</Text>
                    </View>
                  ))}
                </View>
              </Card>

              <Card>
                <SectionHeader title={t('last7Days')} />
                <View style={{ flexDirection: 'row', alignItems: 'flex-end', gap: 8, height: 120 }}>
                  {stats.days.map((day) => (
                    <View key={day.label} style={{ flex: 1, alignItems: 'center', justifyContent: 'flex-end', height: '100%', gap: 6 }}>
                      <View style={{
                        width: '70%',
                        maxWidth: 30,
                        height: Math.max(4, Math.round((day.count / maxWeek) * 84)),
                        borderRadius: 6,
                        backgroundColor: day.count ? theme.colors.brand : theme.colors.surface3,
                      }} />
                      <Text style={{ fontSize: 9, fontWeight: '600', color: theme.colors.muted }}>{day.label}</Text>
                    </View>
                  ))}
                </View>
              </Card>
            </>
          )}
        </ScrollView>
      </SafeAreaView>
    </Screen>
  );
}
