import { useCallback, useState } from 'react';
import {
  Alert,
  Image,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  View,
} from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import Ionicons from '@expo/vector-icons/Ionicons';
import { BrandMark } from '../components/BrandMark';
import * as ImagePicker from 'expo-image-picker';
import { useFocusEffect, useNavigation } from '@react-navigation/native';
import { useApp } from '../state/AppProvider';
import { categoryLabel, localizedField, useT } from '../i18n';
import { categoryStyle, radius, space } from '../theme';
import {
  CategoryPill,
  Card,
  GhostButton,
  PrimaryButton,
  Screen,
  SectionHeader,
  TextField,
  tap,
} from '../components/ui';
import { isApiScopeCurrent, absoluteUrl, classifyImage, getHistory, logConversation, logEvent, type PickedImage } from '../services/api';
import { classifyErrorKey, describeClassifyError } from '../services/errors';
import { cacheHistory, loadCachedHistory } from '../services/storage';
import type { ClassifyResponse, HistoryItem, Lang } from '../types';

/** Tapping the header language chip cycles through the four official languages. */
const LANG_CYCLE: Lang[] = ['en', 'zh', 'ms', 'ta'];
const LANG_LABEL: Record<Lang, string> = { en: 'EN', zh: '中文', ms: 'BM', ta: 'தமிழ்' };

export default function HomeScreen() {
  const { theme, settings, setLang, apiScope } = useApp();
  const t = useT();
  const navigation = useNavigation<any>();

  const [image, setImage] = useState<PickedImage | null>(null);
  const [question, setQuestion] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [recent, setRecent] = useState<HistoryItem[]>([]);

  const loadRecent = useCallback(async () => {
    try {
      const items = await getHistory(8);
      if (!isApiScopeCurrent(apiScope)) return;
      setRecent(items);
      cacheHistory(apiScope, items);
    } catch {
      const cached = await loadCachedHistory(apiScope);
      if (isApiScopeCurrent(apiScope)) setRecent(cached);
    }
  }, [apiScope]);

  useFocusEffect(useCallback(() => {
    loadRecent();
  }, [loadRecent]));

  const pick = async (source: 'camera' | 'library') => {
    setError(null);

    if (source === 'camera') {
      const permission = await ImagePicker.requestCameraPermissionsAsync();
      if (!permission.granted) {
        Alert.alert(t('permissionTitle'), t('cameraPermission'));
        return;
      }
    } else if (Platform.OS === 'ios') {
      // Android's picker (the system Photo Picker, or ACTION_GET_CONTENT on
      // older releases) returns a read-granted URI without any permission, so
      // asking for one there is unnecessary. It was also broken: on Android 12
      // and below expo-image-picker's request covers WRITE_EXTERNAL_STORAGE,
      // which came back denied, so the picker never opened.
      const permission = await ImagePicker.requestMediaLibraryPermissionsAsync();
      if (!permission.granted) {
        Alert.alert(t('permissionTitle'), t('libraryPermission'));
        return;
      }
    }

    const result = source === 'camera'
      ? await ImagePicker.launchCameraAsync({
          mediaTypes: ['images'],
          quality: 0.8,
          exif: false,
        })
      : await ImagePicker.launchImageLibraryAsync({
          mediaTypes: ['images'],
          quality: 0.8,
          exif: false,
        });

    if (!isApiScopeCurrent(apiScope) || result.canceled || !result.assets?.length) return;
    const asset = result.assets[0];
    tap();
    setImage({
      uri: asset.uri,
      fileName: asset.fileName,
      mimeType: asset.mimeType,
    });
  };

  const summarize = (response: ClassifyResponse) => {
    const first = response.results?.[0];
    if (!first) return '';
    const name = localizedField(first, 'item', settings.lang);
    const category = categoryStyle(first.category, theme.colors);
    const categoryText = categoryLabel(category, settings.lang);
    const reason = localizedField(first, 'reason', settings.lang);
    return `${name}: ${categoryText}. ${reason}`;
  };

  const analyze = async () => {
    if (!image) {
      setError(t('errorNoImage'));
      return;
    }

    setLoading(true);
    setError(null);
    tap();

    try {
      const response = await classifyImage(image, question);
      if (!isApiScopeCurrent(apiScope)) return;
      logEvent('event', 'classify_success');
      logConversation(response.record_id, question, summarize(response)).catch(() => {});
      navigation.navigate('Result', {
        response,
        imageUri: image.uri,
        question,
      });
    } catch (err) {
      if (!isApiScopeCurrent(apiScope)) return;
      // Keep the raw reason in the device log: the UI shows a short message,
      // and a "busy model" and an unreadable photo need different fixes.
      console.warn('[classify] failed:', describeClassifyError(err));
      setError(t(classifyErrorKey(err)));
    } finally {
      if (isApiScopeCurrent(apiScope)) setLoading(false);
    }
  };

  return (
    <Screen>
      <SafeAreaView edges={['top']} style={{ flex: 1 }}>
        <ScrollView
          contentContainerStyle={{ paddingHorizontal: space(5), paddingBottom: 130 }}
          showsVerticalScrollIndicator={false}
        >
          <View style={{ flexDirection: 'row', alignItems: 'center', paddingTop: space(2), marginBottom: space(6) }}>
            <BrandMark size={38} />
            <Text style={{ ...theme.type.headline, marginLeft: space(2.5), fontSize: 19 }}>{t('brand')}</Text>
            <Pressable
              onPress={() => {
                tap();
                setLang(LANG_CYCLE[(LANG_CYCLE.indexOf(settings.lang) + 1) % LANG_CYCLE.length]);
              }}
              style={{
                marginLeft: 'auto',
                flexDirection: 'row',
                alignItems: 'center',
                gap: 6,
                backgroundColor: theme.colors.surface,
                borderWidth: StyleSheet.hairlineWidth,
                borderColor: theme.colors.line,
                borderRadius: radius.pill,
                paddingHorizontal: 12,
                paddingVertical: 7,
              }}
            >
              <Ionicons name="language" size={14} color={theme.colors.muted} />
              <Text style={{ fontSize: 12, fontWeight: '800', color: theme.colors.inkSoft }}>
                {LANG_LABEL[settings.lang]}
              </Text>
            </Pressable>
          </View>

          <Text style={theme.type.display}>
            {t('heroLine1')}
            {'\n'}
            <Text style={{ color: theme.colors.brand }}>{t('heroLine2')}</Text>
          </Text>
          <Text style={{ ...theme.type.body, marginTop: space(3), maxWidth: 330 }}>
            {t('heroSub')}
          </Text>

          <Card style={{ marginTop: space(6), padding: space(4) }}>
            {image ? (
              <View>
                <View style={{ borderRadius: radius.lg, overflow: 'hidden' }}>
                  <Image source={{ uri: image.uri }} style={{ width: '100%', height: 220 }} resizeMode="cover" />
                  <Pressable
                    onPress={() => {
                      tap();
                      setImage(null);
                    }}
                    style={{
                      position: 'absolute',
                      top: 10,
                      right: 10,
                      width: 34,
                      height: 34,
                      borderRadius: 17,
                      alignItems: 'center',
                      justifyContent: 'center',
                      backgroundColor: theme.colors.overlay,
                    }}
                  >
                    <Ionicons name="close" size={17} color="#FFFFFF" />
                  </Pressable>
                  <View style={{
                    position: 'absolute',
                    left: 10,
                    bottom: 10,
                    flexDirection: 'row',
                    alignItems: 'center',
                    gap: 5,
                    backgroundColor: theme.colors.overlay,
                    paddingHorizontal: 9,
                    paddingVertical: 5,
                    borderRadius: radius.pill,
                  }}>
                    <Ionicons name="checkmark-circle" size={13} color="#FFFFFF" />
                    <Text style={{ color: '#FFFFFF', fontSize: 11, fontWeight: '700' }}>{t('retake')}</Text>
                  </View>
                </View>
                <View style={{ flexDirection: 'row', gap: space(2), marginTop: space(3) }}>
                  <GhostButton label={t('retake')} icon="camera-outline" onPress={() => pick('camera')} style={{ flex: 1 }} />
                  <GhostButton label={t('chooseLibrary')} icon="images-outline" onPress={() => pick('library')} style={{ flex: 1 }} />
                </View>
              </View>
            ) : (
              <Pressable
                onPress={() => pick('camera')}
                style={{
                  borderRadius: radius.lg,
                  borderWidth: 1.5,
                  borderStyle: 'dashed',
                  borderColor: theme.colors.line,
                  backgroundColor: theme.colors.surface2,
                  paddingVertical: space(7),
                  paddingHorizontal: space(4),
                  alignItems: 'center',
                }}
              >
                <View style={{
                  width: 58, height: 58, borderRadius: 18, alignItems: 'center', justifyContent: 'center',
                  backgroundColor: theme.colors.surface, marginBottom: space(3),
                  borderWidth: StyleSheet.hairlineWidth, borderColor: theme.colors.line,
                }}>
                  <Ionicons name="camera" size={26} color={theme.colors.brand} />
                </View>
                <Text style={{ ...theme.type.headline, textAlign: 'center' }}>{t('scanCardTitle')}</Text>
                <Text style={{ ...theme.type.caption, marginTop: 4, textAlign: 'center' }}>{t('scanCardSub')}</Text>
                {/* Long translated labels (Tamil, Malay) wrap onto a second row
                    instead of pushing the buttons past the screen edge. */}
                <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: space(2), marginTop: space(4), justifyContent: 'center' }}>
                  <PrimaryButton label={t('takePhoto')} icon="camera" onPress={() => pick('camera')} style={{ minWidth: 128, flexGrow: 1 }} />
                  <GhostButton label={t('chooseLibrary')} icon="images-outline" onPress={() => pick('library')} style={{ flexGrow: 1 }} />
                </View>
              </Pressable>
            )}

            <View style={{ marginTop: space(4) }}>
              <TextField
                label={t('questionLabel')}
                value={question}
                onChangeText={setQuestion}
                placeholder={t('questionPlaceholder')}
                multiline
                style={{ minHeight: 68, paddingTop: space(3) }}
              />
            </View>

            {error ? (
              <View style={{
                marginTop: space(3),
                padding: space(3),
                borderRadius: radius.md,
                backgroundColor: theme.colors.dangerSoft,
              }}>
                <Text style={{ color: theme.colors.danger, fontSize: 13, fontWeight: '600' }}>{error}</Text>
              </View>
            ) : null}

            <PrimaryButton
              label={loading ? t('analyzing') : t('analyze')}
              icon="sparkles"
              loading={loading}
              disabled={!image}
              onPress={analyze}
              style={{ marginTop: space(4) }}
            />

            <View style={{ flexDirection: 'row', gap: 7, marginTop: space(3), alignItems: 'flex-start' }}>
              <Ionicons name="shield-checkmark-outline" size={13} color={theme.colors.muted} style={{ marginTop: 1 }} />
              <Text style={{ ...theme.type.caption, fontSize: 11, flex: 1, lineHeight: 16 }}>
                {t('consentShort')}
              </Text>
            </View>
          </Card>

          <View style={{ marginTop: space(7) }}>
            <SectionHeader
              title={t('recentTitle')}
              actionLabel={recent.length ? t('seeAll') : undefined}
              onAction={() => navigation.navigate('History')}
            />
            {recent.length === 0 ? (
              <Card style={{ paddingVertical: space(6), alignItems: 'center' }}>
                <Ionicons name="time-outline" size={24} color={theme.colors.muted} />
                <Text style={{ ...theme.type.caption, marginTop: 6 }}>{t('noRecent')}</Text>
              </Card>
            ) : (
              <ScrollView horizontal showsHorizontalScrollIndicator={false} contentContainerStyle={{ gap: space(3) }}>
                {recent.map((item) => {
                  const first = item.results?.[0];
                  const name = first
                    ? (localizedField(first, 'item', settings.lang))
                    : item.original_filename;
                  return (
                    <Pressable
                      key={item.file_id}
                      onPress={() => navigation.navigate('HistoryDetail', { item })}
                      style={{
                        width: 156,
                        backgroundColor: theme.colors.surface,
                        borderRadius: radius.md,
                        overflow: 'hidden',
                        borderWidth: StyleSheet.hairlineWidth,
                        borderColor: theme.colors.line,
                      }}
                    >
                      <Image
                        source={{ uri: absoluteUrl(item.file_url) }}
                        style={{ width: '100%', height: 92, backgroundColor: theme.colors.surface2 }}
                        resizeMode="cover"
                      />
                      <View style={{ padding: space(2.5), gap: 4 }}>
                        <Text numberOfLines={2} style={{ fontSize: 13, fontWeight: '700', color: theme.colors.ink }}>
                          {name}
                        </Text>
                        {first ? <CategoryPill category={first.category} compact /> : null}
                      </View>
                    </Pressable>
                  );
                })}
              </ScrollView>
            )}
          </View>
        </ScrollView>
      </SafeAreaView>
    </Screen>
  );
}
