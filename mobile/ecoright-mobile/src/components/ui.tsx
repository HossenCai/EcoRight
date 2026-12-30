import React from 'react';
import {
  ActivityIndicator,
  Platform,
  Pressable,
  StyleSheet,
  Text,
  TextInput,
  TextInputProps,
  View,
  ViewStyle,
} from 'react-native';
import Ionicons from '@expo/vector-icons/Ionicons';
import { LinearGradient } from 'expo-linear-gradient';
import * as Haptics from 'expo-haptics';
import { useApp } from '../state/AppProvider';
import { categoryStyle, radius, space } from '../theme';
import { useT } from '../i18n';

export type IconName = keyof typeof Ionicons.glyphMap;

export function tap(style: Haptics.ImpactFeedbackStyle = Haptics.ImpactFeedbackStyle.Light) {
  if (Platform.OS === 'web') return;
  Haptics.impactAsync(style).catch(() => {});
}

export function Screen({ children, style }: { children: React.ReactNode; style?: ViewStyle }) {
  const { theme } = useApp();
  return <View style={[{ flex: 1, backgroundColor: theme.colors.bg }, style]}>{children}</View>;
}

export function Card({ children, style }: { children: React.ReactNode; style?: ViewStyle }) {
  const { theme } = useApp();
  return (
    <View
      style={[
        {
          backgroundColor: theme.colors.surface,
          borderColor: theme.colors.line,
          borderWidth: StyleSheet.hairlineWidth,
          borderRadius: radius.lg,
          padding: space(4),
        },
        theme.shadow.card,
        style,
      ]}
    >
      {children}
    </View>
  );
}

interface PrimaryButtonProps {
  label: string;
  onPress: () => void;
  icon?: IconName;
  loading?: boolean;
  disabled?: boolean;
  style?: ViewStyle;
}

export function PrimaryButton({ label, onPress, icon, loading, disabled, style }: PrimaryButtonProps) {
  const { theme } = useApp();
  const inactive = disabled || loading;

  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      disabled={inactive}
      onPress={() => {
        tap();
        onPress();
      }}
      style={({ pressed }) => [
        { opacity: inactive ? 0.5 : pressed ? 0.92 : 1, transform: [{ scale: pressed && !inactive ? 0.995 : 1 }] },
        style,
      ]}
    >
      <LinearGradient
        colors={[theme.colors.brand, theme.colors.brandStrong]}
        start={{ x: 0, y: 0 }}
        end={{ x: 1, y: 1 }}
        style={[
          {
            borderRadius: radius.md,
            paddingVertical: space(3.6),
            paddingHorizontal: space(5),
            flexDirection: 'row',
            alignItems: 'center',
            justifyContent: 'center',
            gap: space(2),
          },
          theme.shadow.button,
        ]}
      >
        {loading ? (
          <ActivityIndicator color={theme.dark ? '#04211D' : '#FFFFFF'} size="small" />
        ) : icon ? (
          <Ionicons name={icon} size={18} color={theme.dark ? '#04211D' : '#FFFFFF'} />
        ) : null}
        <Text style={{
          fontSize: 16,
          fontWeight: '700',
          color: theme.dark ? '#04211D' : '#FFFFFF',
          letterSpacing: -0.2,
        }}>
          {label}
        </Text>
      </LinearGradient>
    </Pressable>
  );
}

interface GhostButtonProps {
  label: string;
  onPress: () => void;
  icon?: IconName;
  disabled?: boolean;
  danger?: boolean;
  style?: ViewStyle;
}

export function GhostButton({ label, onPress, icon, disabled, danger, style }: GhostButtonProps) {
  const { theme } = useApp();
  const color = danger ? theme.colors.danger : theme.colors.ink;
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      disabled={disabled}
      onPress={() => {
        tap();
        onPress();
      }}
      style={({ pressed }) => [
        {
          flexDirection: 'row',
          alignItems: 'center',
          justifyContent: 'center',
          gap: space(1.5),
          backgroundColor: danger ? theme.colors.dangerSoft : theme.colors.surface,
          borderColor: danger ? 'transparent' : theme.colors.line,
          borderWidth: StyleSheet.hairlineWidth,
          borderRadius: radius.md,
          paddingVertical: space(3.2),
          paddingHorizontal: space(4),
          opacity: disabled ? 0.45 : pressed ? 0.85 : 1,
        },
        style,
      ]}
    >
      {icon ? <Ionicons name={icon} size={17} color={color} /> : null}
      <Text style={{ color, fontSize: 14, fontWeight: '700' }}>{label}</Text>
    </Pressable>
  );
}

export function IconButton({ icon, onPress, label }: { icon: IconName; onPress: () => void; label: string }) {
  const { theme } = useApp();
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={() => {
        tap();
        onPress();
      }}
      style={({ pressed }) => ({
        width: 40,
        height: 40,
        borderRadius: radius.md,
        alignItems: 'center',
        justifyContent: 'center',
        backgroundColor: theme.colors.surface,
        borderWidth: StyleSheet.hairlineWidth,
        borderColor: theme.colors.line,
        opacity: pressed ? 0.7 : 1,
      })}
    >
      <Ionicons name={icon} size={20} color={theme.colors.ink} />
    </Pressable>
  );
}

export function CategoryPill({ category, compact }: { category: string | undefined; compact?: boolean }) {
  const { theme, settings } = useApp();
  const meta = categoryStyle(category, theme.colors);
  return (
    <View style={{
      flexDirection: 'row',
      alignItems: 'center',
      gap: 5,
      backgroundColor: meta.soft,
      paddingHorizontal: compact ? 8 : 11,
      paddingVertical: compact ? 3 : 5,
      borderRadius: radius.pill,
      alignSelf: 'flex-start',
    }}>
      <View style={{ width: 6, height: 6, borderRadius: 3, backgroundColor: meta.color }} />
      <Text style={{ color: meta.color, fontSize: compact ? 10 : 12, fontWeight: '700' }}>
        {meta[settings.lang] || meta.en}
      </Text>
    </View>
  );
}

export function ConfidenceBar({ value, color, showLabel }: { value: number; color?: string; showLabel?: boolean }) {
  const { theme } = useApp();
  const t = useT();
  const pct = Math.round(Math.max(0, Math.min(1, value)) * 100);
  return (
    <View style={{ gap: 5 }}>
      {showLabel ? (
        <View style={{ flexDirection: 'row', justifyContent: 'space-between' }}>
          <Text style={{ ...theme.type.caption, fontWeight: '700' }}>{t('confidence')}</Text>
          <Text style={{ ...theme.type.caption, fontWeight: '700', color: theme.colors.inkSoft }}>{pct}%</Text>
        </View>
      ) : null}
      <View style={{ height: 6, borderRadius: 3, backgroundColor: theme.colors.surface3, overflow: 'hidden' }}>
        <View style={{ width: `${pct}%`, height: '100%', borderRadius: 3, backgroundColor: color || theme.colors.brand }} />
      </View>
    </View>
  );
}

export function SectionHeader({ title, actionLabel, onAction }: { title: string; actionLabel?: string; onAction?: () => void }) {
  const { theme } = useApp();
  return (
    // Wraps rather than overflowing: Tamil/Malay labels are much wider than
    // English, and a long "see all" used to run off the screen edge.
    <View style={{
      flexDirection: 'row',
      alignItems: 'center',
      flexWrap: 'wrap',
      gap: space(2),
      justifyContent: 'space-between',
      marginBottom: space(3),
    }}>
      <Text style={[theme.type.headline, { flexShrink: 1 }]}>{title}</Text>
      {actionLabel && onAction ? (
        <Pressable onPress={onAction} hitSlop={8} style={{ marginLeft: 'auto' }}>
          <Text style={{ color: theme.colors.brand, fontSize: 14, fontWeight: '700' }}>{actionLabel}</Text>
        </Pressable>
      ) : null}
    </View>
  );
}

export function TextField({
  label,
  style,
  ...props
}: TextInputProps & { label?: string }) {
  const { theme } = useApp();
  return (
    <View style={{ gap: 6 }}>
      {label ? <Text style={theme.type.label}>{label}</Text> : null}
      <TextInput
        placeholderTextColor={theme.colors.muted}
        style={[{
          backgroundColor: theme.colors.surface2,
          borderColor: theme.colors.line,
          borderWidth: StyleSheet.hairlineWidth,
          borderRadius: radius.md,
          paddingHorizontal: space(3.5),
          paddingVertical: space(3),
          color: theme.colors.ink,
          fontSize: 15,
          minHeight: 46,
        }, style]}
        {...props}
      />
    </View>
  );
}

export function Segmented<T extends string>({
  options,
  value,
  onChange,
  columns = 0,
}: {
  options: { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
  /** Wrap into a grid with this many columns (0 = single row). */
  columns?: number;
}) {
  const { theme } = useApp();

  const rows: { value: T; label: string }[][] = [];
  if (columns > 0) {
    for (let i = 0; i < options.length; i += columns) rows.push(options.slice(i, i + columns));
  } else {
    rows.push(options);
  }

  return (
    <View style={{
      backgroundColor: theme.colors.surface2,
      borderRadius: radius.md,
      padding: 3,
      borderWidth: StyleSheet.hairlineWidth,
      borderColor: theme.colors.line,
      gap: columns > 0 ? 3 : 0,
    }}>
      {rows.map((row, rowIndex) => (
        <View key={rowIndex} style={{ flexDirection: 'row', gap: columns > 0 ? 3 : 0 }}>
          {row.map((option) => {
            const active = option.value === value;
            return (
              <Pressable
                key={option.value}
                onPress={() => {
                  tap();
                  onChange(option.value);
                }}
                style={{
                  flex: 1,
                  paddingVertical: 8,
                  paddingHorizontal: 6,
                  borderRadius: radius.sm,
                  alignItems: 'center',
                  backgroundColor: active ? theme.colors.surface : 'transparent',
                }}
              >
                <Text
                  numberOfLines={1}
                  style={{
                    fontSize: 13,
                    fontWeight: '700',
                    color: active ? theme.colors.ink : theme.colors.muted,
                  }}
                >
                  {option.label}
                </Text>
              </Pressable>
            );
          })}
        </View>
      ))}
    </View>
  );
}

export function EmptyState({
  icon,
  title,
  text,
  actionLabel,
  onAction,
}: {
  icon: IconName;
  title: string;
  text?: string;
  actionLabel?: string;
  onAction?: () => void;
}) {
  const { theme } = useApp();
  return (
    <View style={{
      alignItems: 'center',
      paddingVertical: space(12),
      paddingHorizontal: space(6),
      borderWidth: 1,
      borderStyle: 'dashed',
      borderColor: theme.colors.line,
      borderRadius: radius.lg,
    }}>
      <View style={{
        width: 56, height: 56, borderRadius: 18, alignItems: 'center', justifyContent: 'center',
        backgroundColor: theme.colors.surface2, marginBottom: space(3),
      }}>
        <Ionicons name={icon} size={26} color={theme.colors.muted} />
      </View>
      <Text style={{ ...theme.type.headline, textAlign: 'center' }}>{title}</Text>
      {text ? (
        <Text style={{ ...theme.type.caption, textAlign: 'center', marginTop: 6, maxWidth: 300, lineHeight: 20 }}>
          {text}
        </Text>
      ) : null}
      {actionLabel && onAction ? (
        <GhostButton label={actionLabel} onPress={onAction} style={{ marginTop: space(4) }} />
      ) : null}
    </View>
  );
}

export function StatTile({ label, value, sub }: { label: string; value: string; sub?: string }) {
  const { theme } = useApp();
  return (
    <View style={{
      flex: 1,
      backgroundColor: theme.colors.surface,
      borderWidth: StyleSheet.hairlineWidth,
      borderColor: theme.colors.line,
      borderRadius: radius.md,
      padding: space(3.5),
    }}>
      <Text style={theme.type.label}>{label}</Text>
      <Text style={{ fontSize: 26, fontWeight: '800', letterSpacing: -0.8, color: theme.colors.ink, marginTop: 4 }}>
        {value}
      </Text>
      {sub ? <Text style={{ ...theme.type.caption, marginTop: 1 }}>{sub}</Text> : null}
    </View>
  );
}

export function Divider() {
  const { theme } = useApp();
  return <View style={{ height: StyleSheet.hairlineWidth, backgroundColor: theme.colors.line, marginVertical: space(4) }} />;
}
