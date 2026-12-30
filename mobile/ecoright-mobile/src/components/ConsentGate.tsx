import { Linking, Modal, ScrollView, Text, View } from 'react-native';
import Ionicons from '@expo/vector-icons/Ionicons';
import { useApp } from '../state/AppProvider';
import { useT } from '../i18n';
import { space, radius } from '../theme';
import { PrimaryButton, GhostButton, tap } from './ui';
import { PRIVACY_URL, PRIVACY_URL_CONFIGURED } from '../config';

/**
 * First-run training-consent prompt.
 *
 * Both stores require an explicit choice before user photos are kept for model
 * training, and a passive notice under the scan button is not consent. The
 * prompt is shown once; either answer still lets the user classify items.
 */
export function ConsentGate() {
  const { theme, settings, hydrated, decideConsent } = useApp();
  const t = useT();

  const visible = hydrated && !settings.consentDecided;

  const openPolicy = () => {
    if (!PRIVACY_URL_CONFIGURED) return;
    tap();
    Linking.openURL(PRIVACY_URL).catch(() => undefined);
  };

  return (
    <Modal
      visible={visible}
      transparent
      animationType="fade"
      // The user must answer; the Android back button should not dismiss it.
      onRequestClose={() => undefined}
    >
      <View
        style={{
          flex: 1,
          backgroundColor: 'rgba(0,0,0,0.45)',
          justifyContent: 'flex-end',
        }}
      >
        <View
          style={{
            backgroundColor: theme.colors.surface,
            borderTopLeftRadius: radius.xl,
            borderTopRightRadius: radius.xl,
            paddingHorizontal: space(5),
            paddingTop: space(6),
            paddingBottom: space(8),
            maxHeight: '88%',
          }}
        >
          <ScrollView showsVerticalScrollIndicator={false}>
            <View
              style={{
                width: 52,
                height: 52,
                borderRadius: 16,
                alignItems: 'center',
                justifyContent: 'center',
                backgroundColor: theme.colors.brandSoft,
                marginBottom: space(4),
              }}
            >
              <Ionicons name="shield-checkmark-outline" size={26} color={theme.colors.brand} />
            </View>

            <Text style={{ ...theme.type.title, marginBottom: space(3) }}>
              {t('consentGateTitle')}
            </Text>
            <Text style={{ ...theme.type.body, color: theme.colors.inkSoft, lineHeight: 22 }}>
              {t('consentGateBody')}
            </Text>
            <Text style={{ ...theme.type.caption, color: theme.colors.muted, marginTop: space(3), lineHeight: 18 }}>
              {t('consentGateDetail')}
            </Text>

            {PRIVACY_URL_CONFIGURED ? (
              <Text
                onPress={openPolicy}
                accessibilityRole="link"
                style={{
                  fontSize: 13,
                  fontWeight: '700',
                  color: theme.colors.brand,
                  marginTop: space(4),
                }}
              >
                {t('privacyPolicyLink')}
              </Text>
            ) : null}

            <PrimaryButton
              label={t('consentGateAllow')}
              icon="checkmark"
              onPress={() => {
                tap();
                decideConsent(true);
              }}
              style={{ marginTop: space(5) }}
            />
            <GhostButton
              label={t('consentGateDecline')}
              onPress={() => {
                tap();
                decideConsent(false);
              }}
              style={{ marginTop: space(2) }}
            />
          </ScrollView>
        </View>
      </View>
    </Modal>
  );
}
