import { useState } from 'react';
import {
  Alert,
  Image,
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
import { formatDateTime, useT } from '../i18n';
import { radius, space } from '../theme';
import { GhostButton, Screen } from '../components/ui';
import { ResultItemCard } from '../components/ResultItemCard';
import { isApiScopeCurrent, absoluteUrl, deleteHistory, sendFeedback } from '../services/api';
import type { FeedbackPayload } from '../types';
import type { RootStackParamList } from '../navigation';

type Props = NativeStackScreenProps<RootStackParamList, 'HistoryDetail'>;

export default function HistoryDetailScreen({ navigation, route }: Props) {
  const { theme, settings, apiScope } = useApp();
  const t = useT();
  const { item } = route.params;
  const [deleting, setDeleting] = useState(false);

  const handleFeedback = async (payload: Omit<FeedbackPayload, 'record_id'>) => {
    if (!isApiScopeCurrent(apiScope) || !item.record_id) return;
    try {
      await sendFeedback({ record_id: item.record_id, ...payload });
    } catch {
      if (!isApiScopeCurrent(apiScope)) return;
      Alert.alert(t('errorServer'));
      throw new Error('feedback failed');
    }
  };

  const remove = () => {
    Alert.alert(t('deleteScanTitle'), t('deleteScanText'), [
      { text: t('cancel'), style: 'cancel' },
      {
        text: t('delete'),
        style: 'destructive',
        onPress: async () => {
          if (!isApiScopeCurrent(apiScope)) return;
          setDeleting(true);
          try {
            await deleteHistory(item.file_id);
            if (!isApiScopeCurrent(apiScope)) return;
            navigation.goBack();
          } catch {
            if (!isApiScopeCurrent(apiScope)) return;
            setDeleting(false);
            Alert.alert(t('errorServer'));
          }
        },
      },
    ]);
  };

  return (
    <Screen>
      <SafeAreaView edges={['top']} style={{ flex: 1 }}>
        <View style={{
          flexDirection: 'row',
          alignItems: 'center',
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
          <View style={{ flex: 1 }}>
            <Text style={{ ...theme.type.headline, fontSize: 19 }}>{t('historyTitle')}</Text>
            <Text style={theme.type.caption}>{formatDateTime(item.uploaded_at, settings.lang, true)}</Text>
          </View>
        </View>

        <ScrollView contentContainerStyle={{ paddingHorizontal: space(5), paddingBottom: 60 }} showsVerticalScrollIndicator={false}>
          <View style={{ borderRadius: radius.xl, overflow: 'hidden', marginTop: space(2) }}>
            <Image source={{ uri: absoluteUrl(item.file_url) }} style={{ width: '100%', height: 250 }} resizeMode="cover" />
            <LinearGradient
              colors={['transparent', 'rgba(4,15,12,0.7)']}
              style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height: 100 }}
            />
            {item.text_query ? (
              <View style={{ position: 'absolute', left: space(4), right: space(4), bottom: space(3.5) }}>
                <Text style={{ color: 'rgba(255,255,255,0.75)', fontSize: 10, fontWeight: '800', letterSpacing: 1 }}>
                  {t('questionLabel').toUpperCase()}
                </Text>
                <Text style={{ color: '#FFFFFF', fontSize: 14, fontWeight: '600', marginTop: 2 }}>{item.text_query}</Text>
              </View>
            ) : null}
          </View>

          <View style={{ gap: space(3), marginTop: space(4) }}>
            {item.results?.length ? item.results.map((result, index) => (
              <ResultItemCard
                key={`${result.item}-${index}`}
                item={result}
                recordId={item.record_id}
                onFeedback={handleFeedback}
              />
            )) : (
              <View style={{
                padding: space(5),
                borderRadius: radius.lg,
                backgroundColor: theme.colors.surface,
                alignItems: 'center',
              }}>
                <Ionicons name="information-circle-outline" size={22} color={theme.colors.muted} />
                <Text style={{ ...theme.type.caption, marginTop: 6 }}>{t('noData')}</Text>
              </View>
            )}
          </View>

          <GhostButton
            label={t('delete')}
            icon="trash-outline"
            danger
            disabled={deleting}
            onPress={remove}
            style={{ marginTop: space(5) }}
          />
        </ScrollView>
      </SafeAreaView>
    </Screen>
  );
}
